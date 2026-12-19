//! `POST /api/leads`: captura de contactos. Rate limit (tower-governor) y
//! autorizacion de datos (Ley 1581 de 2012) obligatoria y sin premarcar.
use crate::handlers::leads as h;
use crate::middleware::{rate_limit_layer, Limiter};
use crate::state::AppState;
use axum::{routing::post, Router};

pub fn router(limiter: &Limiter) -> Router<AppState> {
    Router::new().route("/", post(h::create).layer(rate_limit_layer(limiter)))
}
