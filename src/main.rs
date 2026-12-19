//! Syscore: sitio corporativo + CMS. Punto de entrada.
mod auth;
mod config;
mod handlers;
mod models;
mod repositories;
mod routes;
mod services;

use std::net::SocketAddr;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cfg = config::Config::from_env()?;
    // TODO: pool SQLx, migraciones, cache inicial, capa de sesion, rate limit.
    let app = routes::router();

    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    tracing::info!("escuchando en {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
