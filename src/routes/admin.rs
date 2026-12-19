//! CMS (`/admin`). Protegido con axum-login; roles `owner` y `editor`.
//! `POST /admin/login` lleva rate limit (tower-governor).
//!
//! Capas: sin sesion se redirige a `/admin/login`; con sesion pero sin el
//! permiso del rol la respuesta es 403. Cada grupo exige un permiso distinto.
use crate::auth::{Backend, Permission};
use crate::handlers::{admin as h, admin_carousel as carousel, admin_content as content, admin_media as media, admin_people as people, admin_settings as settings};
use crate::middleware::{rate_limit_layer, Limiter, UPLOAD_BODY_BYTES};
use crate::state::AppState;
use axum::{
    extract::DefaultBodyLimit,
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

    // Ajustes globales y WhatsApp: owner y editor.
    let site_settings = Router::new()
        .route("/settings", get(settings::form).post(settings::save))
        .route("/cache/refresh", post(h::refresh_cache))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageSettings));

    let services = Router::new()
        .route("/services", get(content::services_list).post(content::service_create))
        .route("/services/new", get(content::service_new))
        .route("/services/{id}", get(content::service_edit).post(content::service_update))
        .route("/services/{id}/active", post(content::service_set_active))
        .route("/services/{id}/order", post(content::service_set_order))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageServices));

    let sections = Router::new()
        .route("/sections", get(content::sections_list).post(content::section_create))
        .route("/sections/new", get(content::section_new))
        .route("/sections/{id}", get(content::section_edit).post(content::section_update))
        .route("/sections/{id}/active", post(content::section_set_active))
        .route("/sections/{id}/order", post(content::section_set_order))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageSections));

    // Carrusel de la portada: mismo permiso que las secciones.
    let carousel_slides = Router::new()
        .route("/carousel", get(carousel::list).post(carousel::create))
        .route("/carousel/new", get(carousel::new))
        .route("/carousel/{id}", get(carousel::edit).post(carousel::update))
        .route("/carousel/{id}/active", post(carousel::set_active))
        .route("/carousel/{id}/order", post(carousel::set_order))
        .route("/carousel/{id}/move", post(carousel::move_slide))
        .route("/carousel/{id}/delete", post(carousel::delete))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageSections));

    // Biblioteca multimedia. Solo la subida admite un cuerpo grande (ver `middleware::limit_body`).
    let media_library = Router::new()
        .route(
            "/media",
            get(media::library).merge(post(media::upload).layer(DefaultBodyLimit::max(UPLOAD_BODY_BYTES))),
        )
        .route("/media/{id}/alt", post(media::update_alt))
        .route("/media/{id}/delete", post(media::delete))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageMedia));

    // Solicitudes de contacto: owner y editor.
    let leads = Router::new()
        .route("/leads", get(people::leads))
        .route("/leads/{id}/status", post(people::lead_set_status))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageLeads));

    // Administradores: solo owner.
    let owner_only = Router::new()
        .route("/users", get(people::users).post(people::user_create))
        .route("/users/{id}/active", post(people::user_set_active))
        .route("/users/{id}/password", post(people::user_reset_password))
        .route_layer(permission_required!(Backend, login_url = LOGIN_URL, Permission::ManageUsers));

    open.merge(authenticated)
        .merge(site_settings)
        .merge(services)
        .merge(sections)
        .merge(carousel_slides)
        .merge(media_library)
        .merge(leads)
        .merge(owner_only)
}
