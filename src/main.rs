//! Syscore: sitio corporativo + CMS. Punto de entrada.
mod auth;
mod config;
mod error;
mod handlers;
mod middleware;
mod models;
mod repositories;
mod routes;
mod services;
mod state;

use services::cache::CacheHandle;
use sqlx::postgres::PgPoolOptions;
use state::AppState;
use std::{net::SocketAddr, sync::Arc, time::Duration};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "syscore=info,tower_http=info".into()),
        )
        .init();

    let cfg = Arc::new(config::Config::from_env()?);

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&cfg.database_url)
        .await
        .map_err(|e| format!("no se pudo conectar a la base de datos: {e}"))?;

    // Las migraciones de `migrations/` se aplican a mano en Supabase (ver docs/supabase-setup.md).
    let cache = CacheHandle::new();
    cache.refresh_cache(&pool).await?;

    let store = auth::session_store(&pool).await?;
    let auth_layer = auth::auth_layer(store, pool.clone(), &cfg);
    let limiters = routes::Limiters::new(cfg.client_ip_header.as_deref());

    if !cfg.cookie_secure {
        tracing::warn!("COOKIE_SECURE=false: use esto solo en desarrollo local por HTTP");
    }
    match &cfg.client_ip_header {
        Some(h) => tracing::info!("IP del cliente desde la cabecera {h}, con respaldo en la IP del par TCP"),
        None => tracing::info!("IP del cliente desde el par TCP (CLIENT_IP_HEADER vacio)"),
    }

    let supabase = services::storage::SupabaseStorage::from_config(&cfg);
    if !supabase.is_configured() {
        tracing::warn!("SUPABASE_URL o SUPABASE_SERVICE_ROLE_KEY vacios: la subida de imagenes quedara desactivada");
    }
    let storage: services::storage::SharedStorage = Arc::new(supabase);

    let state = AppState { pool, cache, config: cfg.clone(), storage };
    let app = routes::router(state, auth_layer, &limiters);

    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    tracing::info!("escuchando en {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    // `ConnectInfo` hace falta para el limite por IP del par TCP.
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
