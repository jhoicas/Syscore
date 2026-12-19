//! CMS (`/admin`). Protegido con axum-login; roles `owner` y `editor`.
//! `POST /admin/login` lleva rate limit (tower-governor).
//!
//! Capas: sin sesion se redirige a `/admin/login`; con sesion pero sin el
//! permiso del rol la respuesta es 403.
use crate::auth::{Backend, Permission};
use crate::handlers::admin as h;
use crate::middleware::{rate_limit_layer, Limiter};
use crate::state::AppState;
use axum::{
    routing::{get, post},
    Router,
};
use axum_login::{login_required, permission_required};

const LOGIN_URL: &str = "/admin/login";

pub fn router(login_limiter: &Limiter) -> Router<AppState> {
    // Publicas: formulario y envio (este ultimo con rate limit, solo POST).
    let open = Router::new().route(
        "/login",
        get(h::login_form).post(h::login).layer(rate_limit_layer(login_limiter)),
    );

    // Cualquier administrador autenticado.
    let authenticated = Router::new()
        .route("/", get(h::dashboard))
        .route("/logout", post(h::logout))
        .route_layer(login_required!(Backend, login_url = LOGIN_URL));

    // Leads: owner y editor.
    let leads = Router::new()
        .route("/leads", get(h::leads))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageLeads));

    // Ajustes (refrescar cache): owner y editor.
    let settings = Router::new()
        .route("/cache/refresh", post(h::refresh_cache))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageSettings));

    // Administradores: solo owner.
    let owner_only = Router::new()
        .route("/users", get(h::users))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageUsers));

    open.merge(authenticated).merge(leads).merge(settings).merge(owner_only)
    // Prompt 4: CRUD de services, page_sections, site_settings y media (cada uno llama a refresh_cache).
}
