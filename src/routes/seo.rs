//! SEO dinamico: sitemap.xml y robots.txt generados desde la base de datos.
use crate::handlers::seo as h;
use axum::{routing::get, Router};

pub fn router() -> Router {
    Router::new()
        .route("/sitemap.xml", get(h::sitemap))
        .route("/robots.txt", get(h::robots))
}
