//! `POST /api/leads`: captura de contactos. Rate limit (tower-governor) y
//! autorizacion de datos (Ley 1581 de 2012) obligatoria y sin premarcar.
use crate::handlers::leads as h;
use axum::{routing::post, Router};

pub fn router() -> Router {
    Router::new().route("/", post(h::create))
}
