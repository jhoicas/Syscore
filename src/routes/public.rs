//! Rutas publicas: inicio, servicios en su URL canonica `/{slug}` y politica de datos. Responden desde la cache.
use crate::handlers::public as h;
use crate::state::AppState;
use axum::{routing::get, Router};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(h::home))
        .route("/politica-de-datos", get(h::data_policy))
        .route("/healthz", get(h::healthz))
        // URL antigua: redirige a la canonica.
        .route("/servicios/{slug}", get(h::legacy_service_redirect))
        // Las rutas fijas (sitemap.xml, /admin, /static...) tienen prioridad sobre este comodin.
        .route("/{slug}", get(h::service_detail))
}
