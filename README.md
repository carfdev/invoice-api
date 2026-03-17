# Invoice API

A robust, high-performance B2G/B2B Invoice Generation Platform built with Rust, Axum, and PostgreSQL. This project features strict mTLS (Mutual TLS) for secure B2B traffic and a dedicated internal administration API.

## Features

- **High-Performance Backend**: Built with the Axum web framework and Tokio runtime.
- **Secure Communication**: Support for strict mTLS B2B traffic on port 8443.
- **Dual Router Architecture**: Separate public API and internal administration routers.
- **PostgreSQL Integration**: Scalable database layer using SQLx with connection pooling.
- **mTLS Client Validation**: Automatic extraction and validation of client certificate Common Names (CN).
- **Comprehensive Logging**: Structured logging using `tracing` and `tracing-subscriber`.
- **Environment Configuration**: Easy setup via `.env` files.

## Prerequisites

- **Rust**: Latest stable version (2024 edition).
- **PostgresSQL**: A running instance for data storage.
- **SQLx CLI**: For database migrations.

## Getting Started

### 1. Setup Environment

Create a `.env` file in the root directory:

```bash
DATABASE_URL=postgres://username:password@localhost/invoice_api
INTERNAL_ADMIN_API_KEY=your_secure_admin_key
```

### 2. Database Migrations

Ensure your database is running and apply migrations:

```bash
sqlx database create
sqlx migrate run
```

### 3. Certificates

For mTLS support, ensure you have the following certificates in the `certs/` directory:
- `internal_ca.crt` (Root CA)
- `server.crt` (Server certificate)
- `server.key` (Server private key)

### 4. Running the Application

Start the server in development mode:

```bash
cargo run
```

The server will listen on:
- **mTLS B2B Traffic**: `0.0.0.0:8443`
- **Internal Admin Traffic**: `127.0.0.1:9090`

## Project Structure

- `src/app`: Application logic, routers, and state management.
- `src/domain`: Core domain models and logic.
- `src/handlers`: HTTP request handlers.
- `src/infrastructure`: Database repositories and external integrations.
- `src/middleware`: Custom authentication and logging middleware.
- `src/services`: Business logic services (e.g., document generation).

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Author

- **carfdev** - [GitHub Profile](https://github.com/carfdev)
