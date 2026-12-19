//! Composicion del router. Cada submodulo expone su `router()`.
use axum::Router;
use tower_http::services::ServeDir;

pub mod admin;
pub mod leads;
pub mod public;
pub mod seo;

pub fn router() -> Router {
    Router::new()
        .merge(public::router())
        .merge(seo::router())
        .nest("/admin", admin::router())
        .nest("/api/leads", leads::router())
        .nest_service("/static", ServeDir::new("static"))
}
