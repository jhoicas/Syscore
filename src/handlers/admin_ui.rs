//! Piezas compartidas por las vistas del panel: estructura (barra lateral), avisos HTMX y utilidades.
use crate::auth::{AdminUser, AuthSession, Role};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use askama::Template;
use axum::{
    http::{HeaderName, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
};
use time::{OffsetDateTime, UtcOffset};

pub struct NavItem {
    pub href: &'static str,
    pub label: &'static str,
    pub current: bool,
}

/// Datos de la barra de navegacion y del usuario en sesion; lo lleva cada pagina del panel.
pub struct Shell {
    pub user_name: String,
    pub user_email: String,
    pub role_label: &'static str,
    pub nav: Vec<NavItem>,
}

pub fn role_label(role: Role) -> &'static str {
    match role {
        Role::Owner => "Propietario",
        Role::Editor => "Editor",
    }
}

impl Shell {
    /// `active`: clave de la seccion actual (`panel`, `settings`, `services`, `sections`, `carousel`, `media`, `leads`, `users`).
    pub fn new(user: &AdminUser, active: &str) -> Self {
        let is_owner = user.role == Role::Owner;
        let mut items: Vec<(&str, &'static str, &'static str)> = vec![
            ("panel", "/admin", "Panel"),
            ("settings", "/admin/settings", "Ajustes y WhatsApp"),
            ("services", "/admin/services", "Servicios"),
            ("sections", "/admin/sections", "Portada"),
            ("carousel", "/admin/carousel", "Carrusel"),
            ("media", "/admin/media", "Biblioteca de imágenes"),
            ("leads", "/admin/leads", "Solicitudes"),
        ];
        if is_owner {
            items.push(("users", "/admin/users", "Administradores"));
        }
        Self {
            user_name: user.full_name.clone(),
            user_email: user.email.clone(),
            role_label: role_label(user.role),
            nav: items
                .into_iter()
                .map(|(key, href, label)| NavItem { href, label, current: key == active })
                .collect(),
        }
    }
}

/// Usuario de la sesion. Las guardas de ruta ya exigieron sesion; esto solo lo entrega.
pub async fn current_user(auth: &AuthSession) -> AppResult<AdminUser> {
    auth.user().await.ok_or_else(|| AppError::Session("peticion sin sesion tras la guarda".into()))
}

pub fn page<T: Template>(template: T) -> AppResult<Html<String>> {
    Ok(Html(template.render()?))
}

// ---------------------------------------------------------------------------
// Avisos HTMX
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "admin/partials/feedback.html")]
struct Feedback<'a> {
    ok: bool,
    messages: &'a [String],
}

fn feedback(status: StatusCode, ok: bool, messages: &[String]) -> AppResult<Response> {
    let body = Feedback { ok, messages }.render()?;
    Ok((status, Html(body)).into_response())
}

/// Aviso de exito (200).
pub fn ok_fragment(message: &str) -> AppResult<Response> {
    feedback(StatusCode::OK, true, &[message.to_string()])
}

/// Aviso de error (por defecto 422). El navegador lo muestra donde apunte el formulario.
pub fn error_fragment(errors: Vec<String>) -> AppResult<Response> {
    feedback(StatusCode::UNPROCESSABLE_ENTITY, false, &errors)
}

pub fn error_fragment_with(status: StatusCode, message: &str) -> AppResult<Response> {
    feedback(status, false, &[message.to_string()])
}

/// Redirige el navegador (HTMX) tras una alta o una subida.
pub fn hx_redirect(url: &'static str) -> Response {
    let mut response = StatusCode::OK.into_response();
    response.headers_mut().insert(HeaderName::from_static("hx-redirect"), HeaderValue::from_static(url));
    response
}

/// Muestra el aviso en otro elemento (por ejemplo, el mensaje de una fila) en vez del destino original.
pub fn retarget(mut response: Response, selector: &str) -> Response {
    let headers = response.headers_mut();
    if let Ok(v) = HeaderValue::from_str(selector) {
        headers.insert(HeaderName::from_static("hx-retarget"), v);
    }
    headers.insert(HeaderName::from_static("hx-reswap"), HeaderValue::from_static("innerHTML"));
    response
}

/// Respuesta vacia que retira del DOM el elemento indicado (borrados).
pub fn remove_element(selector: &str) -> Response {
    let mut response = StatusCode::OK.into_response();
    let headers = response.headers_mut();
    if let Ok(v) = HeaderValue::from_str(selector) {
        headers.insert(HeaderName::from_static("hx-retarget"), v);
    }
    headers.insert(HeaderName::from_static("hx-reswap"), HeaderValue::from_static("outerHTML"));
    response
}

pub const CACHE_WARNING: &str = "Se guardó, pero no se pudo actualizar el contenido público. Use «Actualizar contenido público» en el Panel.";

/// Recarga la cache publica tras un guardado. `false` si fallo (el cambio ya esta en la base).
pub async fn refresh_public_cache(state: &AppState) -> bool {
    match state.cache.refresh_cache(&state.pool).await {
        Ok(()) => true,
        Err(error) => {
            tracing::error!(%error, "no se pudo refrescar la cache tras guardar");
            false
        }
    }
}

pub fn is_unique_violation(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Database(db) if db.is_unique_violation())
}

// ---------------------------------------------------------------------------
// Formato
// ---------------------------------------------------------------------------

/// Fecha y hora en Colombia (UTC-5, sin horario de verano): `19/12/2026 10:40`.
pub fn format_co(at: OffsetDateTime) -> String {
    let at = at.to_offset(UtcOffset::from_hms(-5, 0, 0).expect("offset valido"));
    format!(
        "{:02}/{:02}/{} {:02}:{:02}",
        at.day(),
        u8::from(at.month()),
        at.year(),
        at.hour(),
        at.minute()
    )
}

/// `573184705573` -> `+57 318 470 5573`; otros largos -> `+<digitos>`.
pub fn display_phone(number: &str) -> String {
    let d: String = number.chars().filter(char::is_ascii_digit).collect();
    if d.len() == 12 && d.starts_with("57") {
        format!("+57 {} {} {}", &d[2..5], &d[5..8], &d[8..])
    } else if d.is_empty() {
        String::new()
    } else {
        format!("+{d}")
    }
}

pub fn format_size(bytes: i64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KiB", (bytes + 1023) / 1024)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_shown_in_colombia_time() {
        // 2026-12-19 15:40 UTC = 10:40 en Colombia.
        let at = OffsetDateTime::from_unix_timestamp(1_797_694_800).unwrap();
        assert_eq!(format_co(at), "19/12/2026 10:40");
        // Cruza la medianoche hacia atras: 02:00 UTC del 1 de enero = 21:00 del 31 de diciembre.
        let at = OffsetDateTime::from_unix_timestamp(1_798_768_800).unwrap();
        assert_eq!(format_co(at), "31/12/2026 21:00");
    }

    #[test]
    fn phone_display() {
        assert_eq!(display_phone("573184705573"), "+57 318 470 5573");
        assert_eq!(display_phone("13055550100"), "+13055550100");
        assert_eq!(display_phone(""), "");
    }

    #[test]
    fn sizes() {
        assert_eq!(format_size(1), "1 KiB");
        assert_eq!(format_size(2048), "2 KiB");
        assert_eq!(format_size(5 * 1024 * 1024), "5.0 MiB");
    }

    #[test]
    fn feedback_escapes_messages_and_marks_errors_as_alerts() {
        let html = Feedback { ok: false, messages: &["<script>x</script>".to_string()] }.render().unwrap();
        assert!(!html.contains("<script>") && html.contains(r#"role="alert""#));
        let ok = Feedback { ok: true, messages: &["Listo".to_string()] }.render().unwrap();
        assert!(ok.contains(r#"role="status""#));
    }

    #[test]
    fn htmx_helpers_set_their_headers() {
        let r = hx_redirect("/admin/media");
        assert_eq!(r.headers()["hx-redirect"], "/admin/media");
        let r = remove_element("#media-1");
        assert_eq!(r.headers()["hx-retarget"], "#media-1");
        assert_eq!(r.headers()["hx-reswap"], "outerHTML");
    }
}
