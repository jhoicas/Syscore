//! `/admin/carousel`: diapositivas del carrusel de la portada. Cada cambio refresca la cache publica.
use crate::auth::AuthSession;
use crate::error::{AppError, AppResult};
use crate::handlers::admin_content::{order_error, parse_order, ActiveForm, OrderForm};
use crate::handlers::admin_ui::*;
use crate::models::{CarouselSlide, MediaAsset};
use crate::repositories::{self, carousel_slides::CarouselSlideInput};
use crate::services::forms::SlideForm;
use crate::state::AppState;
use askama::Template;
use axum::{
    extract::{Form, Path, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Template)]
#[template(path = "admin/carousel.html")]
pub struct CarouselTemplate {
    pub shell: Shell,
    pub slides: Vec<CarouselSlide>,
}

#[derive(Template)]
#[template(path = "admin/partials/slide_row.html")]
pub struct SlideRowTemplate {
    pub s: CarouselSlide,
}

#[derive(Default)]
pub struct SlideFormView {
    pub eyebrow: String,
    pub title: String,
    pub body: String,
    pub image_url: String,
    pub alt_text: String,
    pub cta_label: String,
    pub cta_url: String,
    pub sort_order: i32,
    pub is_active: bool,
}

impl From<&CarouselSlide> for SlideFormView {
    fn from(s: &CarouselSlide) -> Self {
        Self {
            eyebrow: s.eyebrow.clone(),
            title: s.title.clone(),
            body: s.body.clone(),
            image_url: s.image_url.clone().unwrap_or_default(),
            alt_text: s.alt_text.clone(),
            cta_label: s.cta_label.clone().unwrap_or_default(),
            cta_url: s.cta_url.clone().unwrap_or_default(),
            sort_order: s.sort_order,
            is_active: s.is_active,
        }
    }
}

#[derive(Template)]
#[template(path = "admin/carousel_form.html")]
pub struct SlideFormTemplate {
    pub shell: Shell,
    pub f: SlideFormView,
    /// `None` al crear.
    pub id: Option<Uuid>,
    pub media: Vec<MediaAsset>,
}

pub async fn list(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let slides = repositories::carousel_slides::list_all(&state.pool).await?;
    page(CarouselTemplate { shell: Shell::new(&user, "carousel"), slides })
}

pub async fn new(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let (slides, media) = tokio::try_join!(
        repositories::carousel_slides::list_all(&state.pool),
        repositories::media_assets::list(&state.pool)
    )?;
    let next_order = slides.iter().map(|s| s.sort_order).max().unwrap_or(0) + 10;
    let f = SlideFormView { sort_order: next_order, is_active: true, ..Default::default() };
    page(SlideFormTemplate { shell: Shell::new(&user, "carousel"), f, id: None, media })
}

pub async fn edit(State(state): State<AppState>, auth: AuthSession, Path(id): Path<Uuid>) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let (slide, media) = tokio::try_join!(
        repositories::carousel_slides::find_by_id(&state.pool, id),
        repositories::media_assets::list(&state.pool)
    )?;
    let slide = slide.ok_or(AppError::NotFound)?;
    page(SlideFormTemplate { shell: Shell::new(&user, "carousel"), f: (&slide).into(), id: Some(id), media })
}

pub async fn create(State(state): State<AppState>, Form(form): Form<SlideForm>) -> AppResult<Response> {
    let input: CarouselSlideInput = match form.validate() {
        Ok(i) => i,
        Err(errors) => return error_fragment(errors),
    };
    repositories::carousel_slides::create(&state.pool, &input).await?;
    if refresh_public_cache(&state).await {
        Ok(hx_redirect("/admin/carousel"))
    } else {
        error_fragment_with(StatusCode::INTERNAL_SERVER_ERROR, CACHE_WARNING)
    }
}

pub async fn update(State(state): State<AppState>, Path(id): Path<Uuid>, Form(form): Form<SlideForm>) -> AppResult<Response> {
    let input = match form.validate() {
        Ok(i) => i,
        Err(errors) => return error_fragment(errors),
    };
    if repositories::carousel_slides::update(&state.pool, id, &input).await? == 0 {
        return Err(AppError::NotFound);
    }
    if refresh_public_cache(&state).await {
        ok_fragment("Diapositiva guardada. La portada ya la refleja.")
    } else {
        error_fragment_with(StatusCode::INTERNAL_SERVER_ERROR, CACHE_WARNING)
    }
}

fn row(slide: Option<CarouselSlide>) -> AppResult<Response> {
    let s = slide.ok_or(AppError::NotFound)?;
    Ok(Html(SlideRowTemplate { s }.render()?).into_response())
}

pub async fn set_active(State(state): State<AppState>, Path(id): Path<Uuid>, Form(form): Form<ActiveForm>) -> AppResult<Response> {
    let updated = repositories::carousel_slides::set_active(&state.pool, id, form.active == "true").await?;
    refresh_public_cache(&state).await;
    row(updated)
}

pub async fn set_order(State(state): State<AppState>, Path(id): Path<Uuid>, Form(form): Form<OrderForm>) -> AppResult<Response> {
    let Some(order) = parse_order(&form.sort_order) else { return order_error() };
    let updated = repositories::carousel_slides::set_sort_order(&state.pool, id, order).await?;
    refresh_public_cache(&state).await;
    row(updated)
}

#[derive(Deserialize)]
pub struct MoveForm {
    /// `up` o `down`.
    #[serde(default)]
    pub dir: String,
}

/// Posicion nueva de `id` al moverlo una casilla, o `None` si no se mueve (extremo o direccion invalida).
pub(crate) fn moved_order(ids: &[Uuid], id: Uuid, dir: &str) -> Option<Vec<Uuid>> {
    let pos = ids.iter().position(|i| *i == id)?;
    let target = match dir {
        "up" if pos > 0 => pos - 1,
        "down" if pos + 1 < ids.len() => pos + 1,
        _ => return None,
    };
    let mut next = ids.to_vec();
    next.swap(pos, target);
    Some(next)
}

/// Sube o baja una diapositiva y renumera todas (10, 20, 30...): sin empates posibles.
pub async fn move_slide(State(state): State<AppState>, Path(id): Path<Uuid>, Form(form): Form<MoveForm>) -> AppResult<Response> {
    let ids: Vec<Uuid> = repositories::carousel_slides::list_all(&state.pool).await?.into_iter().map(|s| s.id).collect();
    if !ids.contains(&id) {
        return Err(AppError::NotFound);
    }
    if let Some(next) = moved_order(&ids, id, &form.dir) {
        repositories::carousel_slides::renumber(&state.pool, &next).await?;
        refresh_public_cache(&state).await;
    }
    Ok(hx_redirect("/admin/carousel"))
}

pub async fn delete(State(state): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Response> {
    if repositories::carousel_slides::delete(&state.pool, id).await? == 0 {
        return Err(AppError::NotFound);
    }
    refresh_public_cache(&state).await;
    Ok(remove_element(&format!("#slide-{id}")).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_swaps_neighbours_and_stops_at_the_ends() {
        let ids: Vec<Uuid> = (0..3).map(|_| Uuid::new_v4()).collect();
        let down = moved_order(&ids, ids[0], "down").unwrap();
        assert_eq!(down, vec![ids[1], ids[0], ids[2]]);
        let up = moved_order(&ids, ids[2], "up").unwrap();
        assert_eq!(up, vec![ids[0], ids[2], ids[1]]);
        assert!(moved_order(&ids, ids[0], "up").is_none() && moved_order(&ids, ids[2], "down").is_none());
        assert!(moved_order(&ids, ids[1], "sideways").is_none() && moved_order(&ids, Uuid::new_v4(), "up").is_none());
    }
}
