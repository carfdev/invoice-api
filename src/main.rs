use dotenvy::dotenv;
use sqlx::postgres::PgPoolOptions;
use std::{env, sync::Arc, error::Error, time::Duration, net::SocketAddr};
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, registry, EnvFilter, fmt::layer};

use hyper::{body::Incoming, Request};
use hyper_util::{rt::{TokioExecutor, TokioIo}, server::conn::auto};
use tokio::net::TcpListener;
use tower::ServiceExt;
use rustls::crypto::ring::default_provider;

use invoice_api::{
    app::{router::{create_public_api_router, create_internal_admin_router}, state::AppState},
    infrastructure::{
        db::{
        company_repo::PostgresCompanyRepository,
        document_repo::PostgresDocumentRepository,
        invoice_repo::PostgresInvoiceRepository,
        metrics_repo::PostgresMetricsRepository,
    },
    security::mtls::{build_tls_acceptor, extract_common_name},
    storage::LocalStorageClient,
    },
    services::document_gen::DocumentGenerationService,
    middleware::auth::TlsClientInfo,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let _ = default_provider().install_default();

    // 1. Initialize Telemetry (Structured Logging)
    registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "invoice_api=debug,tower_http=info,axum=info".into()),
        )
        .with(layer().with_target(false))
        .init();

    info!("Starting B2B Invoice Generation Platform...");

    // 2. Load Environment Variables
    dotenv().ok();
    let db_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let admin_api_key = env::var("INTERNAL_ADMIN_API_KEY")
        .expect("FATAL: INTERNAL_ADMIN_API_KEY must be set in your .env file");

    // 3. Initialize Database Connection Pool
    // Production sizing: Match this to your available Postgres connections and Tokio worker threads.
    let pool = PgPoolOptions::new()
        .max_connections(50)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&db_url)
        .await?;
    
    info!("Database connection pool established.");

    // 4. Dependency Injection: Instantiate Repositories
    let company_repo = Arc::new(PostgresCompanyRepository::new(pool.clone()));
    let invoice_repo = Arc::new(PostgresInvoiceRepository::new(pool.clone()));
    let document_repo = Arc::new(PostgresDocumentRepository::new(pool.clone()));
    let metrics_repo = Arc::new(PostgresMetricsRepository::new(pool.clone()));

    // 5. Instantiate Domain Services
    let storage_client = Arc::new(LocalStorageClient::new());
    let document_service = Arc::new(DocumentGenerationService::new(
        invoice_repo.clone(),
        document_repo.clone(),
        metrics_repo.clone(),
        storage_client,
    ));

    // 6. Construct the Global Application State
    let app_state = AppState {
        company_repo,
        invoice_repo,
        document_repo,
        metrics_repo,
        document_service, // You will need to add this field to AppState in `src/app/state.rs`
        admin_api_key,
    };

    // 7. Initialize the Axum Router
    let public_app = create_public_api_router(app_state.clone());
    let admin_app = create_internal_admin_router(app_state);

    tokio::spawn(async move {
        let admin_addr = SocketAddr::from(([127, 0, 0, 1], 9090));
        tracing::info!("Listening for internal ADMIN traffic on {}", admin_addr);
        
        let listener = TcpListener::bind(admin_addr)
            .await
            .expect("Could not bind to administrative port");
            
        if let Err(e) = axum::serve(listener, admin_app).await {
            tracing::error!("Administrative server failed: {}", e);
        }
    });

    // 8. Configure mTLS (Mutual TLS)
    // In a real deployment, you would load the CA certificate that signs your clients,
    // and configure Rustls to strictly demand and verify client certificates against it.
    // For brevity, we assume the certs exist in a `certs/` directory.
    let tls_acceptor = build_tls_acceptor(
        "certs/internal_ca.crt", // Your CA's root certificate
        "certs/server.crt",      // Server certificate
        "certs/server.key",      // Server private key
    )
    .await
    .expect("Critical failure building mTLS configuration");
    
    // (Note: To strictly enforce mTLS, you must build a custom Rustls ServerConfig 
    // that sets `with_client_cert_verifier` pointing to your internal CA root).

    // 9. Bind to Port and Start Server
    let listener = TcpListener::bind("0.0.0.0:8443").await?;
    tracing::info!("Listening for strict mTLS B2B traffic on 0.0.0.0:8443");

    // We use axum_server to handle the TLS termination natively in Rust
    // This loop processes concurrent connections at asynchronous speed
    loop {
        // Accept physical TCP connection
        let (tcp_stream, remote_addr) = match listener.accept().await {
            Ok(conn) => conn,
            Err(_) => continue,
        };

        let tls_acceptor = tls_acceptor.clone();
        let app = public_app.clone();

        // Delegate each connection to a Tokio worker thread
        tokio::spawn(async move {
            // A. Perform TLS handshake
            let tls_stream = match tls_acceptor.accept(tcp_stream).await {
                Ok(stream) => stream,
                Err(e) => {
                    tracing::warn!("mTLS handshake failed from {}: {}", remote_addr, e);
                    return;
                }
            };

            // B. Extract the validated client certificate!
            let (_, server_connection) = tls_stream.get_ref();
            let certs = match server_connection.peer_certificates() {
                Some(certs) if !certs.is_empty() => certs,
                _ => return, // If no cert, disconnect.
            };

            // C. Parse Common Name (Pass raw bytes)
            let cn = match extract_common_name(certs[0].as_ref()) {
                Ok(name) => name,
                Err(e) => {
                    tracing::warn!("Invalid certificate from {}: {}", remote_addr, e);
                    return;
                }
            };
            
            tracing::info!("Network connection authorized for company: {}", cn);

            // D. THE INTERCEPTOR: Inject the CN into the HTTP request
            let hyper_service = hyper::service::service_fn(move |mut req: Request<Incoming>| {
                // Insert struct into the request
                req.extensions_mut().insert(TlsClientInfo {
                    common_name: cn.clone(),
                });
                // Pass control to the Axum Router
                app.clone().oneshot(req)
            });

            // E. Deliver the stream to Hyper (Rust's native HTTP engine)
            if let Err(err) = auto::Builder::new(TokioExecutor::new())
                .serve_connection(TokioIo::new(tls_stream), hyper_service)
                .await
            {
                tracing::debug!("Connection closed for {}: {}", remote_addr, err);
            }
        });
    }
}