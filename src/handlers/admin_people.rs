//! `/admin/leads` (solicitudes de contacto) y `/admin/users` (administradores, solo owner).
use crate::auth::{password, AuthSession};
use crate::error::{AppError, AppResult};
use crate::handlers::admin_ui::*;
use crate::models::Lead;
use crate::repositories::{self, admin_users::AdminUserRow};
use crate::services::forms::{parse_lead_status, validate_password, NewAdminForm, LEAD_STATUSES};
use crate::services::whatsapp::lead_chat_link;
use crate::state::AppState;
use askama::Template;
use axum::{
    extract::{Form, Path, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use serde::Deserialize;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Leads
// ---------------------------------------------------------------------------

pub struct LeadView {
    pub lead: Lead,
    pub created: String,
    pub consent: String,
    pub wa_link: Option<String>,
}

impl LeadView {
    fn new(lead: Lead, company: &str) -> Self {
        let wa_link = lead.phone.as_deref().and_then(|p| lead_chat_link(p, &lead.full_name, company));
        Self { created: format_co(lead.created_at), consent: format_co(lead.consent_timestamp), lead, wa_link }
    }
}

#[cfg(test)]
impl LeadView {
    pub fn for_test(lead: Lead) -> Self {
        Self::new(lead, "SYSCORE S.A.S.")
    }
}

pub struct StatusTab {
    pub key: &'static str,
    pub label: &'static str,
    pub count: i64,
    pub current: bool,
}

#[derive(Template)]
#[template(path = "admin/leads.html")]
pub struct LeadsTemplate {
    pub shell: Shell,
    pub leads: Vec<LeadView>,
    pub tabs: Vec<StatusTab>,
}

#[derive(Template)]
#[template(path = "admin/partials/lead_item.html")]
pub struct LeadItemTemplate {
    pub l: LeadView,
}

#[derive(Deserialize)]
pub struct LeadsQuery {
    #[serde(default)]
    pub estado: String,
}

fn status_label(status: &str) -> &'static str {
    match status {
        "nuevo" => "Nuevas",
        "contactado" => "Contactadas",
        _ => "Cerradas",
    }
}

async fn company_name(state: &AppState) -> String {
    state.cache.snapshot().await.settings.map(|s| s.company_name).unwrap_or_else(|| "SYSCORE S.A.S.".into())
}

pub async fn leads(
    State(state): State<AppState>,
    auth: AuthSession,
    Query(query): Query<LeadsQuery>,
) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let filter = parse_lead_status(&query.estado);
    let (rows, counts) = tokio::try_join!(
        repositories::leads::list_filtered(&state.pool, filter, 200),
        repositories::leads::counts_by_status(&state.pool),
    )?;
    let company = company_name(&state).await;
    let total: i64 = counts.iter().map(|(_, n)| n).sum();
    let count_of = |status: &str| counts.iter().find(|(s, _)| s == status).map_or(0, |(_, n)| *n);

    let mut tabs = vec![StatusTab { key: "", label: "Todas", count: total, current: filter.is_none() }];
    tabs.extend(LEAD_STATUSES.iter().map(|s| StatusTab {
        key: s,
        label: status_label(s),
        count: count_of(s),
        current: filter == Some(*s),
    }));
    page(LeadsTemplate {
        shell: Shell::new(&user, "leads"),
        leads: rows.into_iter().map(|l| LeadView::new(l, &company)).collect(),
        tabs,
    })
}

#[derive(Deserialize)]
pub struct StatusForm {
    #[serde(default)]
    pub status: String,
}

pub async fn lead_set_status(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Form(form): Form<StatusForm>,
) -> AppResult<Response> {
    let Some(status) = parse_lead_status(&form.status) else {
        return Ok(retarget(
            error_fragment_with(StatusCode::UNPROCESSABLE_ENTITY, "Estado no válido.")?,
            "#flash",
        ));
    };
    let lead = repositories::leads::set_status(&state.pool, id, status).await?.ok_or(AppError::NotFound)?;
    let company = company_name(&state).await;
    Ok(Html(LeadItemTemplate { l: LeadView::new(lead, &company) }.render()?).into_response())
}

// ---------------------------------------------------------------------------
// Administradores (solo owner: la ruta exige Permission::ManageUsers)
// ---------------------------------------------------------------------------

pub struct UserView {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub role_label: &'static str,
    pub is_active: bool,
    pub is_self: bool,
    pub created: String,
}

impl UserView {
    fn new(row: AdminUserRow, current: Uuid) -> Self {
        Self {
            is_self: row.id == current,
            role_label: if row.role == "owner" { "Propietario" } else { "Editor" },
            created: format_co(row.created_at),
            id: row.id,
            email: row.email,
            full_name: row.full_name,
            is_active: row.is_active,
        }
    }
}

#[derive(Template)]
#[template(path = "admin/users.html")]
pub struct UsersTemplate {
    pub shell: Shell,
    pub users: Vec<UserView>,
    pub min_password: usize,
}

#[derive(Template)]
#[template(path = "admin/partials/user_row.html")]
pub struct UserRowTemplate {
    pub u: UserView,
    pub min_password: usize,
}

pub async fn users(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let rows = repositories::admin_users::list(&state.pool).await?;
    page(UsersTemplate {
        shell: Shell::new(&user, "users"),
        users: rows.into_iter().map(|r| UserView::new(r, user.id)).collect(),
        min_password: crate::services::forms::MIN_PASSWORD_CHARS,
    })
}

/// Argon2id es costoso: se calcula fuera del hilo del runtime.
async fn hash(password: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || password::hash_password(&password))
        .await
        .map_err(|e| AppError::Internal(format!("tarea de hash interrumpida: {e}")))?
        .map_err(|e| AppError::Internal(format!("no se pudo calcular el hash: {e}")))
}

pub async fn user_create(State(state): State<AppState>, Form(form): Form<NewAdminForm>) -> AppResult<Response> {
    let new = match form.validate() {
        Ok(n) => n,
        Err(errors) => return error_fragment(errors),
    };
    let password_hash = hash(new.password).await?;
    match repositories::admin_users::create(&state.pool, &new.email, &password_hash, &new.full_name, new.role).await {
        Ok(_) => Ok(hx_redirect("/admin/users")),
        Err(e) if is_unique_violation(&e) => error_fragment(vec!["Ya existe un administrador con ese correo.".into()]),
        Err(e) => Err(e.into()),
    }
}

#[derive(Deserialize)]
pub struct UserActiveForm {
    #[serde(default)]
    pub active: String,
}

pub async fn user_set_active(
    State(state): State<AppState>,
    auth: AuthSession,
    Path(id): Path<Uuid>,
    Form(form): Form<UserActiveForm>,
) -> AppResult<Response> {
    let me = current_user(&auth).await?;
    let active = form.active == "true";
    // Nadie puede dejar el panel sin propietario activo: el owner no se desactiva a si mismo.
    if !active && id == me.id {
        return Ok(retarget(
            error_fragment_with(StatusCode::FORBIDDEN, "No puede desactivar su propia cuenta.")?,
            &format!("#user-msg-{id}"),
        ));
    }
    if repositories::admin_users::set_active(&state.pool, id, active).await? == 0 {
        return Err(AppError::NotFound);
    }
    let row = repositories::admin_users::find_by_id(&state.pool, id).await?.ok_or(AppError::NotFound)?;
    let template = UserRowTemplate {
        u: UserView::new(row, me.id),
        min_password: crate::services::forms::MIN_PASSWORD_CHARS,
    };
    Ok(Html(template.render()?).into_response())
}

#[derive(Deserialize)]
pub struct PasswordForm {
    #[serde(default)]
    pub password: String,
}

pub async fn user_reset_password(
    State(state): State<AppState>,
    auth: AuthSession,
    Path(id): Path<Uuid>,
    Form(form): Form<PasswordForm>,
) -> AppResult<Response> {
    let me = current_user(&auth).await?;
    let area = format!("#user-msg-{id}");
    if let Err(message) = validate_password(&form.password) {
        return Ok(retarget(error_fragment_with(StatusCode::UNPROCESSABLE_ENTITY, &message)?, &area));
    }
    let password_hash = hash(form.password).await?;
    if repositories::admin_users::update_password_hash(&state.pool, id, &password_hash).await? == 0 {
        return Err(AppError::NotFound);
    }
    // El hash de la sesion cambia: las sesiones abiertas de esa cuenta se cierran solas.
    let message = if id == me.id {
        "Contraseña actualizada. Su sesión se cerrará: ingrese de nuevo con la nueva contraseña."
    } else {
        "Contraseña restablecida. Las sesiones abiertas de esa cuenta se cerraron."
    };
    Ok(retarget(ok_fragment(message)?, &area))
}
