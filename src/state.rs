//! Estado compartido de la aplicacion.
use crate::config::Config;
use crate::services::cache::CacheHandle;
use crate::services::storage::SharedStorage;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cache: CacheHandle,
    pub config: Arc<Config>,
    /// Almacenamiento de imagenes (Supabase Storage en produccion, memoria en pruebas).
    pub storage: SharedStorage,
}
