//! `/admin/settings`: configuracion global y WhatsApp. Cada guardado refresca la cache publica.
use crate::auth::AuthSession;
use crate::error::{AppError, AppResult};
use crate::handlers::admin_ui::*;
use crate::models::SiteSettings;
use crate::repositories;
use crate::services::forms::{SettingsForm, SOCIAL_NETWORKS};
use crate::services::whatsapp::whatsapp_link;
use crate::state::AppState;
use askama::Template;
use axum::{
    extract::{Form, State},
    http::StatusCode,
    response::{Html, Response},
};

pub struct SocialField {
    /// Nombre del campo del formulario (`social_instagram`).
    pub field: String,
    pub label: &'static str,
    pub value: String,
}

pub struct SettingsView {
    pub whatsapp_number: String,
    pub whatsapp_default_message: String,
    pub company_name: String,
    pub address: String,
    pub email: String,
    pub city: String,
    pub hero_title: String,
    pub hero_subtitle: String,
    pub data_policy_text: String,
    pub socials: Vec<SocialField>,
    /// Enlace de prueba con los valores guardados.
    pub wa_link: String,
}

impl From<&SiteSettings> for SettingsView {
    fn from(s: &SiteSettings) -> Self {
        Self {
            whatsapp_number: s.whatsapp_number.clone(),
            whatsapp_default_message: s.whatsapp_default_message.clone(),
            company_name: s.company_name.clone(),
            address: s.address.clone(),
            email: s.email.clone(),
            city: s.city.clone(),
            hero_title: s.hero_title.clone(),
            hero_subtitle: s.hero_subtitle.clone(),
            data_policy_text: s.data_policy_text.clone(),
            socials: SOCIAL_NETWORKS
                .iter()
                .map(|(key, label)| SocialField {
                    field: format!("social_{key}"),
                    label,
                    value: s.social_links.get(*key).and_then(|v| v.as_str()).unwrap_or("").to_string(),
                })
                .collect(),
            wa_link: whatsapp_link(&s.whatsapp_number, &s.whatsapp_default_message),
        }
    }
}

#[derive(Template)]
#[template(path = "admin/settings.html")]
pub struct SettingsTemplate {
    pub shell: Shell,
    pub f: SettingsView,
}

async fn load(state: &AppState) -> AppResult<SiteSettings> {
    repositories::site_settings::get(&state.pool)
        .await?
        .ok_or_else(|| AppError::Internal("site_settings no tiene la fila id = 1 (falta el seed)".into()))
}

pub async fn form(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let current = load(&state).await?;
    page(SettingsTemplate { shell: Shell::new(&user, "settings"), f: SettingsView::from(&current) })
}

pub async fn save(State(state): State<AppState>, Form(form): Form<SettingsForm>) -> AppResult<Response> {
    let current = load(&state).await?;
    let updated = match form.validate(&current) {
        Ok(s) => s,
        Err(errors) => return error_fragment(errors),
    };
    repositories::site_settings::update(&state.pool, &updated).await?;
    // El boton flotante, los CTA, el pie y el JSON-LD leen de la cache: se actualiza ya, sin reiniciar.
    if refresh_public_cache(&state).await {
        ok_fragment("Cambios guardados. El sitio público ya usa los nuevos datos.")
    } else {
        error_fragment_with(StatusCode::INTERNAL_SERVER_ERROR, CACHE_WARNING)
    }
}
