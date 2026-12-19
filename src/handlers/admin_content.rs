//! `/admin/services` y `/admin/sections`: contenido publico editable. Cada guardado refresca la cache.
use crate::auth::AuthSession;
use crate::error::{AppError, AppResult};
use crate::handlers::admin_ui::*;
use crate::models::{MediaAsset, PageSection, Service};
use crate::repositories::{self, page_sections::PageSectionInput, services::ServiceInput};
use crate::services::forms::{SectionForm, ServiceForm};
use crate::state::AppState;
use askama::Template;
use axum::{
    extract::{Form, Path, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use serde::Deserialize;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Servicios
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "admin/services.html")]
pub struct ServicesTemplate {
    pub shell: Shell,
    pub services: Vec<Service>,
}

#[derive(Template)]
#[template(path = "admin/partials/service_row.html")]
pub struct ServiceRowTemplate {
    pub s: Service,
}

#[derive(Default)]
pub struct ServiceFormView {
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub body: String,
    pub icon: String,
    pub image_url: String,
    pub sort_order: i32,
    pub is_active: bool,
    pub is_featured: bool,
    pub seo_title: String,
    pub seo_description: String,
}

impl From<&Service> for ServiceFormView {
    fn from(s: &Service) -> Self {
        Self {
            title: s.title.clone(),
            slug: s.slug.clone(),
            summary: s.summary.clone(),
            body: s.body.clone(),
            icon: s.icon.clone().unwrap_or_default(),
            image_url: s.image_url.clone().unwrap_or_default(),
            sort_order: s.sort_order,
            is_active: s.is_active,
            is_featured: s.is_featured,
            seo_title: s.seo_title.clone().unwrap_or_default(),
            seo_description: s.seo_description.clone().unwrap_or_default(),
        }
    }
}

#[derive(Template)]
#[template(path = "admin/service_form.html")]
pub struct ServiceFormTemplate {
    pub shell: Shell,
    pub f: ServiceFormView,
    /// `None` al crear.
    pub id: Option<Uuid>,
    pub media: Vec<MediaAsset>,
}

pub async fn services_list(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let services = repositories::services::list_all(&state.pool).await?;
    page(ServicesTemplate { shell: Shell::new(&user, "services"), services })
}

pub async fn service_new(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let (services, media) = tokio::try_join!(
        repositories::services::list_all(&state.pool),
        repositories::media_assets::list(&state.pool)
    )?;
    let next_order = services.iter().map(|s| s.sort_order).max().unwrap_or(0) + 10;
    let f = ServiceFormView { sort_order: next_order, is_active: true, ..Default::default() };
    page(ServiceFormTemplate { shell: Shell::new(&user, "services"), f, id: None, media })
}

pub async fn service_edit(
    State(state): State<AppState>,
    auth: AuthSession,
    Path(id): Path<Uuid>,
) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let (service, media) = tokio::try_join!(
        repositories::services::find_by_id(&state.pool, id),
        repositories::media_assets::list(&state.pool)
    )?;
    let service = service.ok_or(AppError::NotFound)?;
    page(ServiceFormTemplate { shell: Shell::new(&user, "services"), f: (&service).into(), id: Some(id), media })
}

const SLUG_TAKEN: &str = "Ya existe un servicio con esa dirección (slug). Elija otra.";

pub async fn service_create(State(state): State<AppState>, Form(form): Form<ServiceForm>) -> AppResult<Response> {
    let input: ServiceInput = match form.validate() {
        Ok(i) => i,
        Err(errors) => return error_fragment(errors),
    };
    match repositories::services::create(&state.pool, &input).await {
        Ok(_) => {}
        Err(e) if is_unique_violation(&e) => return error_fragment(vec![SLUG_TAKEN.into()]),
        Err(e) => return Err(e.into()),
    }
    if refresh_public_cache(&state).await {
        Ok(hx_redirect("/admin/services"))
    } else {
        error_fragment_with(StatusCode::INTERNAL_SERVER_ERROR, CACHE_WARNING)
    }
}

pub async fn service_update(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Form(form): Form<ServiceForm>,
) -> AppResult<Response> {
    let input = match form.validate() {
        Ok(i) => i,
        Err(errors) => return error_fragment(errors),
    };
    match repositories::services::update(&state.pool, id, &input).await {
        Ok(0) => return Err(AppError::NotFound),
        Ok(_) => {}
        Err(e) if is_unique_violation(&e) => return error_fragment(vec![SLUG_TAKEN.into()]),
        Err(e) => return Err(e.into()),
    }
    if refresh_public_cache(&state).await {
        ok_fragment("Servicio guardado. El sitio público ya lo refleja.")
    } else {
        error_fragment_with(StatusCode::INTERNAL_SERVER_ERROR, CACHE_WARNING)
    }
}

#[derive(Deserialize)]
pub struct ActiveForm {
    /// `true` activa, cualquier otro valor desactiva (idempotente: repetir no revierte).
    #[serde(default)]
    pub active: String,
}

#[derive(Deserialize)]
pub struct OrderForm {
    #[serde(default)]
    pub sort_order: String,
}

pub(super) fn parse_order(value: &str) -> Option<i32> {
    value.trim().parse::<i32>().ok().filter(|n| (0..=100_000).contains(n))
}

/// Error de un campo de la fila: se muestra en el aviso general, sin tocar la fila.
pub(super) fn order_error() -> AppResult<Response> {
    Ok(retarget(
        error_fragment_with(StatusCode::UNPROCESSABLE_ENTITY, "El orden debe ser un número entero entre 0 y 100000.")?,
        "#flash",
    ))
}

fn row_service(service: Option<Service>) -> AppResult<Response> {
    let s = service.ok_or(AppError::NotFound)?;
    Ok(Html(ServiceRowTemplate { s }.render()?).into_response())
}

pub async fn service_set_active(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Form(form): Form<ActiveForm>,
) -> AppResult<Response> {
    let updated = repositories::services::set_active(&state.pool, id, form.active == "true").await?;
    refresh_public_cache(&state).await;
    row_service(updated)
}

pub async fn service_set_order(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Form(form): Form<OrderForm>,
) -> AppResult<Response> {
    let Some(order) = parse_order(&form.sort_order) else { return order_error() };
    let updated = repositories::services::set_sort_order(&state.pool, id, order).await?;
    refresh_public_cache(&state).await;
    row_service(updated)
}

// ---------------------------------------------------------------------------
// Secciones de portada
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "admin/sections.html")]
pub struct SectionsTemplate {
    pub shell: Shell,
    pub sections: Vec<PageSection>,
}

#[derive(Template)]
#[template(path = "admin/partials/section_row.html")]
pub struct SectionRowTemplate {
    pub s: PageSection,
}

#[derive(Default)]
pub struct SectionFormView {
    pub section_key: String,
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub cta_label: String,
    pub cta_url: String,
    pub image_url: String,
    pub sort_order: i32,
    pub is_active: bool,
}

impl From<&PageSection> for SectionFormView {
    fn from(s: &PageSection) -> Self {
        Self {
            section_key: s.section_key.clone(),
            title: s.title.clone(),
            subtitle: s.subtitle.clone().unwrap_or_default(),
            body: s.body.clone(),
            cta_label: s.cta_label.clone().unwrap_or_default(),
            cta_url: s.cta_url.clone().unwrap_or_default(),
            image_url: s.image_url.clone().unwrap_or_default(),
            sort_order: s.sort_order,
            is_active: s.is_active,
        }
    }
}

#[derive(Template)]
#[template(path = "admin/section_form.html")]
pub struct SectionFormTemplate {
    pub shell: Shell,
    pub f: SectionFormView,
    pub id: Option<Uuid>,
    pub media: Vec<MediaAsset>,
}

pub async fn sections_list(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let sections = repositories::page_sections::list_all(&state.pool).await?;
    page(SectionsTemplate { shell: Shell::new(&user, "sections"), sections })
}

pub async fn section_new(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let (sections, media) = tokio::try_join!(
        repositories::page_sections::list_all(&state.pool),
        repositories::media_assets::list(&state.pool)
    )?;
    let next_order = sections.iter().map(|s| s.sort_order).max().unwrap_or(0) + 10;
    let f = SectionFormView { sort_order: next_order, is_active: true, ..Default::default() };
    page(SectionFormTemplate { shell: Shell::new(&user, "sections"), f, id: None, media })
}

pub async fn section_edit(
    State(state): State<AppState>,
    auth: AuthSession,
    Path(id): Path<Uuid>,
) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let (section, media) = tokio::try_join!(
        repositories::page_sections::find_by_id(&state.pool, id),
        repositories::media_assets::list(&state.pool)
    )?;
    let section = section.ok_or(AppError::NotFound)?;
    page(SectionFormTemplate { shell: Shell::new(&user, "sections"), f: (&section).into(), id: Some(id), media })
}

const KEY_TAKEN: &str = "Ya existe una sección con esa clave. Elija otra.";

pub async fn section_create(State(state): State<AppState>, Form(form): Form<SectionForm>) -> AppResult<Response> {
    let input: PageSectionInput = match form.validate(None) {
        Ok(i) => i,
        Err(errors) => return error_fragment(errors),
    };
    match repositories::page_sections::create(&state.pool, &input).await {
        Ok(_) => {}
        Err(e) if is_unique_violation(&e) => return error_fragment(vec![KEY_TAKEN.into()]),
        Err(e) => return Err(e.into()),
    }
    if refresh_public_cache(&state).await {
        Ok(hx_redirect("/admin/sections"))
    } else {
        error_fragment_with(StatusCode::INTERNAL_SERVER_ERROR, CACHE_WARNING)
    }
}

pub async fn section_update(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Form(form): Form<SectionForm>,
) -> AppResult<Response> {
    // La clave de una sección existente no cambia: las plantillas de portada la usan para encontrarla.
    let existing = repositories::page_sections::find_by_id(&state.pool, id).await?.ok_or(AppError::NotFound)?;
    let input = match form.validate(Some(&existing.section_key)) {
        Ok(i) => i,
        Err(errors) => return error_fragment(errors),
    };
    repositories::page_sections::update(&state.pool, id, &input).await?;
    if refresh_public_cache(&state).await {
        ok_fragment("Sección guardada. El sitio público ya la refleja.")
    } else {
        error_fragment_with(StatusCode::INTERNAL_SERVER_ERROR, CACHE_WARNING)
    }
}

fn row_section(section: Option<PageSection>) -> AppResult<Response> {
    let s = section.ok_or(AppError::NotFound)?;
    Ok(Html(SectionRowTemplate { s }.render()?).into_response())
}

pub async fn section_set_active(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Form(form): Form<ActiveForm>,
) -> AppResult<Response> {
    let updated = repositories::page_sections::set_active(&state.pool, id, form.active == "true").await?;
    refresh_public_cache(&state).await;
    row_section(updated)
}

pub async fn section_set_order(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Form(form): Form<OrderForm>,
) -> AppResult<Response> {
    let Some(order) = parse_order(&form.sort_order) else { return order_error() };
    let updated = repositories::page_sections::set_sort_order(&state.pool, id, order).await?;
    refresh_public_cache(&state).await;
    row_section(updated)
}
