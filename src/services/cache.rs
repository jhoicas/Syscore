//! Cache en memoria compartida para contenido de lectura frecuente.
//! Se invalida al guardar desde el CMS. Lecturas concurrentes, escritura rara.
use crate::models::{PageSection, Service, SiteSetting};
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Default)]
pub struct CacheData {
    pub site_settings: Vec<SiteSetting>,
    pub services: Vec<Service>,
    pub page_sections: Vec<PageSection>,
}

#[derive(Clone, Default)]
pub struct ContentCache(pub Arc<RwLock<CacheData>>);

impl ContentCache {
    pub fn new() -> Self {
        Self::default()
    }
    // TODO: load(&PgPool), invalidate(), getters tipados.
}
