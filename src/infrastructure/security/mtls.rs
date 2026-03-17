use rustls::{server::WebPkiClientVerifier, RootCertStore, ServerConfig};
use std::{fs::File, io::BufReader, path::Path, sync::Arc};
use tokio_rustls::TlsAcceptor;
use x509_parser::prelude::*;

/// Extracts the Common Name (CN) directly from the X.509 certificate bytes.
pub fn extract_common_name(cert_der: &[u8]) -> Result<String, String> {
    let (_, cert) = X509Certificate::from_der(cert_der)
        .map_err(|e| format!("Error parsing X.509 certificate: {:?}", e))?;
    
    // Iterate through Subject attributes looking for the Common Name
    for rdn in cert.subject().iter_common_name() {
        if let Ok(cn) = rdn.attr_value().as_str() {
            return Ok(cn.to_string());
        }
    }
    
    Err("The certificate does not contain a Common Name (CN) field".to_string())
}

/// Builds the TLS Engine
pub async fn build_tls_acceptor(
    ca_cert_path: impl AsRef<Path>,
    server_cert_path: impl AsRef<Path>,
    server_key_path: impl AsRef<Path>,
) -> Result<TlsAcceptor, Box<dyn std::error::Error>> {
    
    // 1. Load CA certificate
    let ca_file = File::open(ca_cert_path.as_ref())?;
    let mut ca_reader = BufReader::new(ca_file);
    let ca_certs = rustls_pemfile::certs(&mut ca_reader).collect::<Result<Vec<_>, _>>()?;

    let mut root_cert_store = RootCertStore::empty();
    for cert in ca_certs {
        root_cert_store.add(cert)?;
    }

    // 2. Strict verifier
    let client_verifier = WebPkiClientVerifier::builder(Arc::new(root_cert_store)).build()?;

    // 3. Load server credentials
    let server_cert_file = File::open(server_cert_path.as_ref())?;
    let mut server_cert_reader = BufReader::new(server_cert_file);
    let server_cert_chain = rustls_pemfile::certs(&mut server_cert_reader).collect::<Result<Vec<_>, _>>()?;

    let server_key_file = File::open(server_key_path.as_ref())?;
    let mut server_key_reader = BufReader::new(server_key_file);
    let server_key = rustls_pemfile::private_key(&mut server_key_reader)?
        .ok_or("No private key found")?;

    let mut server_config = ServerConfig::builder()
        .with_client_cert_verifier(client_verifier)
        .with_single_cert(server_cert_chain, server_key)?;

    server_config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    // Return the Tokio-Rustls Acceptor
    Ok(TlsAcceptor::from(Arc::new(server_config)))
}