//! Estado compartido de la aplicacion.
use crate::config::Config;
use crate::services::cache::CacheHandle;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cache: CacheHandle,
    pub config: Arc<Config>,
}
