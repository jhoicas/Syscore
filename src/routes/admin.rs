//! CMS (`/admin`). Protegido con axum-login; roles `owner` y `editor`.
//! `/admin/login` lleva rate limit (tower-governor).
use crate::handlers::admin as h;
use axum::{routing::get, Router};

pub fn router() -> Router {
    Router::new().route("/login", get(h::login_form))
    // TODO: POST /login, /logout, dashboard, CRUD services/page_sections/site_settings/media, leads
}
