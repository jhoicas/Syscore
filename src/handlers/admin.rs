//! Handlers del CMS (`/admin`). Prompt 3: acceso, sesion y paneles base.
//! El CRUD completo y la subida de media llegan en el Prompt 4.
use crate::auth::{AdminUser, AuthSession, Credentials, Role};
use crate::error::{AppError, AppResult};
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
pub const LOGIN_ERROR: &str = "Correo o contrasena incorrectos.";

#[derive(Template)]
#[template(path = "admin/login.html")]
pub struct LoginTemplate {
    pub error: Option<&'static str>,
}

#[derive(Template)]
#[template(path = "admin/dashboard.html")]
pub struct DashboardTemplate {
    pub user: AdminUser,
    pub is_owner: bool,
}

#[derive(Template)]
#[template(path = "admin/leads.html")]
pub struct LeadsTemplate {
    pub leads: Vec<crate::models::Lead>,
}

pub struct UserView {
    pub email: String,
    pub full_name: String,
    pub role: &'static str,
    pub is_active: bool,
}

#[derive(Template)]
#[template(path = "admin/users.html")]
pub struct UsersTemplate {
    pub users: Vec<UserView>,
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

pub async fn dashboard(auth: AuthSession) -> AppResult<Html<String>> {
    let user = auth.user().await.ok_or(AppError::NotFound)?;
    let is_owner = user.role == Role::Owner;
    Ok(Html(DashboardTemplate { user, is_owner }.render()?))
}

pub async fn leads(State(state): State<AppState>) -> AppResult<Html<String>> {
    let leads = repositories::leads::list(&state.pool, 200).await?;
    Ok(Html(LeadsTemplate { leads }.render()?))
}

pub async fn users(State(state): State<AppState>) -> AppResult<Html<String>> {
    let rows = repositories::admin_users::list(&state.pool).await?;
    let users = rows
        .into_iter()
        .map(|r| UserView {
            email: r.email,
            full_name: r.full_name,
            role: if r.role == "owner" { "Propietario" } else { "Editor" },
            is_active: r.is_active,
        })
        .collect();
    Ok(Html(UsersTemplate { users }.render()?))
}

/// Recarga la cache publica. Los guardados del CMS (Prompt 4) llaman a `refresh_cache`
/// por si mismos; este endpoint sirve para refrescar tras editar la base a mano.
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
