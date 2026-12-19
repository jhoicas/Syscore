//! Handlers del CMS (`/admin`): acceso, sesion y panel de resumen.
//! Ajustes, contenido, media, leads y administradores viven en los modulos `admin_*`.
use crate::auth::{AuthSession, Credentials};
use crate::error::{AppError, AppResult};
use crate::handlers::admin_ui::{current_user, display_phone, page, Shell};
use crate::repositories;
use crate::state::AppState;
use askama::Template;
use axum::{
    extract::{Form, State},
    http::StatusCode,
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;

/// Mensaje unico para cualquier fallo de acceso: no revela si el correo existe.
pub const LOGIN_ERROR: &str = "Correo o contraseña incorrectos.";

#[derive(Template)]
#[template(path = "admin/login.html")]
pub struct LoginTemplate {
    pub error: Option<&'static str>,
}

#[derive(Template)]
#[template(path = "admin/dashboard.html")]
pub struct DashboardTemplate {
    pub shell: Shell,
    pub new_leads: i64,
    pub active_services: i64,
    pub media_count: i64,
    pub whatsapp_display: String,
    pub wa_link: String,
}

#[derive(Deserialize)]
pub struct LoginForm {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub password: String,
}

pub async fn login_form(auth: AuthSession) -> AppResult<Response> {
    if auth.user().await.is_some() {
        return Ok(Redirect::to("/admin").into_response());
    }
    Ok(Html(LoginTemplate { error: None }.render()?).into_response())
}

pub async fn login(auth: AuthSession, Form(form): Form<LoginForm>) -> AppResult<Response> {
    let creds = Credentials { email: form.email.trim().to_lowercase(), password: form.password };
    let user = auth
        .authenticate(creds)
        .await
        .map_err(|e| AppError::Session(e.to_string()))?;

    match user {
        Some(user) => {
            // `login` renueva el id de sesion (evita fijacion de sesion).
            auth.login(&user).await.map_err(|e| AppError::Session(e.to_string()))?;
            Ok(Redirect::to("/admin").into_response())
        }
        None => {
            let page = LoginTemplate { error: Some(LOGIN_ERROR) }.render()?;
            Ok((StatusCode::UNAUTHORIZED, Html(page)).into_response())
        }
    }
}

pub async fn logout(auth: AuthSession) -> AppResult<Redirect> {
    auth.logout().await.map_err(|e| AppError::Session(e.to_string()))?;
    Ok(Redirect::to("/admin/login"))
}

pub async fn dashboard(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let (by_status, active_services, media_count) = tokio::try_join!(
        repositories::leads::counts_by_status(&state.pool),
        repositories::services::count_active(&state.pool),
        repositories::media_assets::count(&state.pool),
    )?;
    let new_leads = by_status.iter().find(|(status, _)| status == "nuevo").map_or(0, |(_, n)| *n);
    let cache = state.cache.snapshot().await;
    let whatsapp_display = cache.settings.as_ref().map(|s| display_phone(&s.whatsapp_number)).unwrap_or_default();
    page(DashboardTemplate {
        shell: Shell::new(&user, "panel"),
        new_leads,
        active_services,
        media_count,
        whatsapp_display,
        wa_link: cache.whatsapp_link(),
    })
}

/// Recarga la cache publica. Cada guardado del CMS llama a `refresh_cache` por si mismo;
/// este endpoint sirve para refrescar tras editar la base a mano.
pub async fn refresh_cache(State(state): State<AppState>) -> AppResult<Redirect> {
    state.cache.refresh_cache(&state.pool).await?;
    Ok(Redirect::to("/admin"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_page_shows_one_generic_error() {
        let html = LoginTemplate { error: Some(LOGIN_ERROR) }.render().unwrap();
        assert!(html.contains(LOGIN_ERROR));
        let clean = LoginTemplate { error: None }.render().unwrap();
        assert!(!clean.contains(LOGIN_ERROR));
    }

    #[test]
    fn login_error_does_not_leak_account_existence() {
        let msg = LOGIN_ERROR.to_lowercase();
        assert!(!msg.contains("no existe") && !msg.contains("inactiv") && !msg.contains("registrad"));
    }
}
