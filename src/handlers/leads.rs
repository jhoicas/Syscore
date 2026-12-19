//! `POST /api/leads`: captura de contactos con autorizacion de datos (Ley 1581 de 2012).
use crate::error::AppResult;
use crate::repositories;
use crate::services::leads::{LeadError, LeadForm};
use crate::state::AppState;
use askama::Template;
use axum::{
    extract::{Form, State},
    http::{HeaderName, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
};

const THANKS: &str = "Gracias. Recibimos su mensaje y le responderemos pronto.";

/// Fragmento HTMX con el resultado. El texto se escapa en la plantilla.
#[derive(Template)]
#[template(
    source = r#"<p class="lead-feedback" role="{% if ok %}status{% else %}alert{% endif %}">{{ message }}</p>"#,
    ext = "html"
)]
struct Feedback<'a> {
    ok: bool,
    message: &'a str,
}

fn fragment(status: StatusCode, ok: bool, message: &str) -> AppResult<Response> {
    let body = Feedback { ok, message }.render()?;
    Ok((status, Html(body)).into_response())
}

/// Los errores se muestran en el aviso del formulario sin reemplazarlo (HTMX).
fn error_fragment(status: StatusCode, message: &str) -> AppResult<Response> {
    let mut response = fragment(status, false, message)?;
    let headers = response.headers_mut();
    headers.insert(HeaderName::from_static("hx-retarget"), HeaderValue::from_static("#lead-form-feedback"));
    headers.insert(HeaderName::from_static("hx-reswap"), HeaderValue::from_static("innerHTML"));
    Ok(response)
}

pub async fn create(State(state): State<AppState>, Form(form): Form<LeadForm>) -> AppResult<Response> {
    let lead = match form.validate() {
        Ok(lead) => lead,
        // Un bot recibe la misma respuesta de exito y no se guarda nada.
        Err(LeadError::Spam) => return fragment(StatusCode::OK, true, THANKS),
        Err(error) => return error_fragment(StatusCode::UNPROCESSABLE_ENTITY, &error.to_string()),
    };

    match repositories::leads::insert(&state.pool, &lead).await {
        Ok(_) => fragment(StatusCode::OK, true, THANKS),
        Err(error) => {
            tracing::error!(%error, "no se pudo guardar el lead");
            error_fragment(
                StatusCode::INTERNAL_SERVER_ERROR,
                "No pudimos guardar su mensaje. Intente de nuevo en unos minutos.",
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_escapes_user_visible_text() {
        let html = Feedback { ok: false, message: "<script>x</script>" }.render().unwrap();
        assert!(!html.contains("<script>"));
        assert!(html.contains(r#"role="alert""#));
    }

    #[test]
    fn error_fragment_retargets_the_feedback_area() {
        let response = error_fragment(StatusCode::UNPROCESSABLE_ENTITY, "x").unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(response.headers()["hx-retarget"], "#lead-form-feedback");
    }
}
