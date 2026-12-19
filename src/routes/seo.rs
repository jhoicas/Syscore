//! SEO dinamico: sitemap.xml, robots.txt y llms.txt generados desde la cache.
use crate::handlers::seo as h;
use crate::state::AppState;
use axum::{routing::get, Router};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/sitemap.xml", get(h::sitemap))
        .route("/robots.txt", get(h::robots))
        .route("/llms.txt", get(h::llms))
}
