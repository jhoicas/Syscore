//! Rutas publicas: inicio, servicios, cobertura, contacto.
use crate::handlers::public as h;
use axum::{routing::get, Router};

pub fn router() -> Router {
    Router::new().route("/", get(h::home))
    // TODO: /servicios, /servicios/{slug}, /cobertura/{zona}, /contacto
}
