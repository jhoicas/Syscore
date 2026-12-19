//! `/admin/media`: biblioteca de imagenes en Supabase Storage.
//!
//! Subida: se valida en el servidor (5 MiB, JPEG/PNG/WebP/AVIF por tipo declarado Y por
//! magic bytes, `alt_text` obligatorio), se sube al bucket y se registra en `media_assets`.
//! Si el registro falla, se retira el objeto subido para no dejar huerfanos.
use crate::auth::AuthSession;
use crate::error::{AppError, AppResult};
use crate::handlers::admin_ui::*;
use crate::models::MediaAsset;
use crate::repositories;
use crate::services::media::{self, MediaError};
use crate::services::storage::StorageError;
use crate::state::AppState;
use askama::Template;
use axum::{
    extract::{Form, Multipart, Path, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use serde::Deserialize;
use uuid::Uuid;

pub struct MediaView {
    pub asset: MediaAsset,
    pub size: String,
    pub created: String,
}

impl From<MediaAsset> for MediaView {
    fn from(asset: MediaAsset) -> Self {
        Self { size: format_size(asset.size_bytes), created: format_co(asset.created_at), asset }
    }
}

#[derive(Template)]
#[template(path = "admin/media.html")]
pub struct MediaTemplate {
    pub shell: Shell,
    pub items: Vec<MediaView>,
}

pub async fn library(State(state): State<AppState>, auth: AuthSession) -> AppResult<Html<String>> {
    let user = current_user(&auth).await?;
    let items = repositories::media_assets::list(&state.pool).await?.into_iter().map(MediaView::from).collect();
    page(MediaTemplate { shell: Shell::new(&user, "media"), items })
}

const NOT_CONFIGURED: &str = "El almacenamiento de imágenes no está configurado (faltan SUPABASE_URL o SUPABASE_SERVICE_ROLE_KEY).";
const UPLOAD_FAILED: &str = "No se pudo subir la imagen. Intente de nuevo en unos minutos.";

fn media_error(error: MediaError) -> AppResult<Response> {
    let status = if error == MediaError::TooLarge { StatusCode::PAYLOAD_TOO_LARGE } else { StatusCode::UNPROCESSABLE_ENTITY };
    error_fragment_with(status, &error.to_string())
}

fn storage_error(error: &StorageError) -> AppResult<Response> {
    match error {
        StorageError::NotConfigured => error_fragment_with(StatusCode::SERVICE_UNAVAILABLE, NOT_CONFIGURED),
        other => {
            tracing::error!(error = %other, "fallo de Supabase Storage");
            error_fragment_with(StatusCode::BAD_GATEWAY, UPLOAD_FAILED)
        }
    }
}

pub async fn upload(
    State(state): State<AppState>,
    auth: AuthSession,
    mut multipart: Multipart,
) -> AppResult<Response> {
    let user = current_user(&auth).await?;

    let mut file: Option<(Option<String>, Vec<u8>)> = None;
    let mut alt_text = String::new();
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(_) => return media_error(MediaError::TooLarge),
        };
        match field.name() {
            Some("file") => {
                let content_type = field.content_type().map(str::to_string);
                match field.bytes().await {
                    Ok(bytes) => file = Some((content_type, bytes.to_vec())),
                    Err(_) => return media_error(MediaError::TooLarge),
                }
            }
            Some("alt_text") => match field.text().await {
                Ok(text) => alt_text = text,
                Err(_) => return media_error(MediaError::AltTooLong),
            },
            _ => {}
        }
    }

    let (content_type, bytes) = file.unwrap_or((None, Vec::new()));
    let image = match media::validate_upload(content_type.as_deref(), bytes, &alt_text) {
        Ok(image) => image,
        Err(error) => return media_error(error),
    };

    let path = media::storage_path(image.kind);
    let size = image.bytes.len() as i64;
    if let Err(error) = state.storage.upload(&path, image.kind.mime(), image.bytes).await {
        return storage_error(&error);
    }

    let url = state.storage.public_url(&path);
    let saved = repositories::media_assets::insert(
        &state.pool,
        &url,
        &path,
        image.kind.mime(),
        size,
        &image.alt_text,
        Some(user.id),
    )
    .await;
    if let Err(error) = saved {
        tracing::error!(%error, %path, "no se pudo registrar la imagen; se retira del almacenamiento");
        if let Err(cleanup) = state.storage.delete(&path).await {
            tracing::error!(error = %cleanup, %path, "no se pudo retirar el objeto huerfano");
        }
        return error_fragment_with(StatusCode::INTERNAL_SERVER_ERROR, UPLOAD_FAILED);
    }
    Ok(hx_redirect("/admin/media"))
}

#[derive(Deserialize)]
pub struct AltForm {
    #[serde(default)]
    pub alt_text: String,
}

pub async fn update_alt(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Form(form): Form<AltForm>,
) -> AppResult<Response> {
    let alt = match media::validate_alt(&form.alt_text) {
        Ok(alt) => alt,
        Err(error) => return media_error(error),
    };
    repositories::media_assets::update_alt(&state.pool, id, &alt).await?.ok_or(AppError::NotFound)?;
    ok_fragment("Texto alternativo guardado.")
}

pub async fn delete(State(state): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Response> {
    let asset = repositories::media_assets::find_by_id(&state.pool, id).await?.ok_or(AppError::NotFound)?;
    let message_area = format!("#media-msg-{id}");

    // No se borra una imagen que el sitio todavia muestra: dejaria enlaces rotos.
    let used_by = repositories::media_assets::used_by(&state.pool, &asset.url).await?;
    if !used_by.is_empty() {
        let message = format!("No se puede eliminar: la usa {}. Cámbiela allí primero.", used_by.join(", "));
        return Ok(retarget(error_fragment_with(StatusCode::CONFLICT, &message)?, &message_area));
    }

    // Primero el objeto en Storage, luego el registro: si Storage falla, el registro sigue y se puede reintentar.
    if let Err(error) = state.storage.delete(&asset.storage_path).await {
        let response = match &error {
            StorageError::NotConfigured => error_fragment_with(StatusCode::SERVICE_UNAVAILABLE, NOT_CONFIGURED)?,
            other => {
                tracing::error!(error = %other, "no se pudo borrar el objeto en Storage");
                error_fragment_with(StatusCode::BAD_GATEWAY, "No se pudo eliminar la imagen del almacenamiento. Intente de nuevo.")?
            }
        };
        return Ok(retarget(response, &message_area));
    }
    repositories::media_assets::delete(&state.pool, id).await?;
    Ok(remove_element(&format!("#media-{id}")).into_response())
}
