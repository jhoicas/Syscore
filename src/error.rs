//! Error de aplicacion con respuesta HTTP generica (sin filtrar detalles internos).
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("base de datos: {0}")]
    Db(#[from] sqlx::Error),
    #[error("plantilla: {0}")]
    Template(#[from] askama::Error),
    #[error("sesion: {0}")]
    Session(String),
    #[error("no encontrado")]
    NotFound,
    #[allow(dead_code)]
    #[error("interno: {0}")]
    Internal(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match &self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "Pagina no encontrada").into_response(),
            other => {
                // El detalle queda en el log; el cliente solo ve un mensaje generico.
                tracing::error!(error = %other, "error interno");
                (StatusCode::INTERNAL_SERVER_ERROR, "Ocurrio un error. Intente de nuevo.").into_response()
            }
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;
