//! Cache en memoria de contenido de lectura frecuente (`Arc<RwLock<SiteCache>>`).
//!
//! Las paginas publicas leen solo de aqui, sin tocar la base. Cada vez que el
//! CMS guarda un cambio se llama `refresh_cache(&pool)`: recarga todo desde
//! Postgres FUERA del candado y luego intercambia el contenido con una
//! escritura breve, de modo que las lecturas nunca esperan a la base de datos.
use crate::models::{PageSection, Service, SiteSettings};
use crate::repositories;
use crate::services::whatsapp::whatsapp_link;
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Instantanea del contenido publico: ajustes, servicios activos y secciones activas.
#[derive(Clone, Debug, Default)]
pub struct SiteCache {
    pub settings: Option<SiteSettings>,
    /// Solo `is_active`, ordenados por `sort_order`.
    pub services: Vec<Service>,
    /// Solo `is_active`, ordenadas por `sort_order`.
    #[allow(dead_code)] // las secciones las lee la portada final (Prompt 5)
    pub sections: Vec<PageSection>,
}

impl SiteCache {
    pub fn service_by_slug(&self, slug: &str) -> Option<&Service> {
        self.services.iter().find(|s| s.slug == slug)
    }

    #[allow(dead_code)]
    pub fn section(&self, key: &str) -> Option<&PageSection> {
        self.sections.iter().find(|s| s.section_key == key)
    }

    /// Enlace `wa.me` con el mensaje por defecto de `site_settings`.
    pub fn whatsapp_link(&self) -> String {
        match &self.settings {
            Some(s) => whatsapp_link(&s.whatsapp_number, &s.whatsapp_default_message),
            None => String::new(),
        }
    }
}

#[derive(Clone, Default)]
pub struct CacheHandle(Arc<RwLock<SiteCache>>);

impl CacheHandle {
    pub fn new() -> Self {
        Self::default()
    }

    /// Copia de la instantanea actual (el contenido es pequeno; la copia evita
    /// mantener el candado mientras se renderiza una plantilla).
    pub async fn snapshot(&self) -> SiteCache {
        self.0.read().await.clone()
    }

    /// Reemplaza el contenido completo.
    pub async fn replace(&self, data: SiteCache) {
        *self.0.write().await = data;
    }

    /// Recarga `site_settings`, `services` y `page_sections` activos y los
    /// publica de forma atomica. Si la base falla, la cache anterior sigue
    /// sirviendo (no queda vacia).
    pub async fn refresh_cache(&self, pool: &PgPool) -> sqlx::Result<()> {
        let (settings, services, sections) = tokio::try_join!(
            repositories::site_settings::get(pool),
            repositories::services::list_active(pool),
            repositories::page_sections::list_active(pool),
        )?;
        self.replace(SiteCache { settings, services, sections }).await;
        tracing::info!("cache de contenido actualizada");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn service(slug: &str, order: i32) -> Service {
        Service {
            id: Uuid::new_v4(),
            title: slug.into(),
            slug: slug.into(),
            summary: String::new(),
            body: String::new(),
            icon: None,
            image_url: None,
            is_featured: false,
            sort_order: order,
            is_active: true,
            seo_title: None,
            seo_description: None,
            updated_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    fn settings() -> SiteSettings {
        SiteSettings {
            id: 1,
            company_name: "SYSCORE S.A.S.".into(),
            whatsapp_number: "573184705573".into(),
            whatsapp_default_message: "Hola, quiero información".into(),
            address: String::new(),
            email: "comercial@syscore.co".into(),
            city: "Cali".into(),
            social_links: json!({}),
            hero_title: "t".into(),
            hero_subtitle: "s".into(),
            data_policy_text: "p".into(),
            updated_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    #[tokio::test]
    async fn starts_empty_and_replace_publishes_content() {
        let cache = CacheHandle::new();
        assert!(cache.snapshot().await.services.is_empty());
        cache
            .replace(SiteCache {
                settings: Some(settings()),
                services: vec![service("desarrollo-de-software", 1)],
                sections: vec![],
            })
            .await;
        let snap = cache.snapshot().await;
        assert!(snap.service_by_slug("desarrollo-de-software").is_some());
        assert!(snap.service_by_slug("no-existe").is_none());
    }

    #[tokio::test]
    async fn clones_share_the_same_state() {
        let a = CacheHandle::new();
        let b = a.clone();
        a.replace(SiteCache { services: vec![service("x", 1)], ..Default::default() }).await;
        assert_eq!(b.snapshot().await.services.len(), 1);
    }

    #[test]
    fn whatsapp_link_comes_from_settings() {
        let cache = SiteCache { settings: Some(settings()), ..Default::default() };
        assert!(cache.whatsapp_link().starts_with("https://wa.me/573184705573?text=Hola%2C"));
        assert_eq!(SiteCache::default().whatsapp_link(), "");
    }
}
