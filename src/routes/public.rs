//! Rutas publicas: inicio y servicios (slugs canonicos). Responden desde la cache.
use crate::handlers::public as h;
use crate::state::AppState;
use axum::{routing::get, Router};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(h::home))
        .route("/servicios/{slug}", get(h::service_detail))
        .route("/healthz", get(h::healthz))
    // Pendiente (siguientes prompts): /cobertura/{zona}, /contacto
}
