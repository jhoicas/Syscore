//! Paginas publicas. Todo se sirve desde la cache en memoria: cero consultas por visita.
use crate::error::{AppError, AppResult};
use crate::models::Service;
use crate::services::cache::SiteCache;
use crate::state::AppState;
use askama::Template;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Html,
};

const FALLBACK_COMPANY: &str = "SYSCORE S.A.S.";

#[derive(Template)]
#[template(path = "public/home.html")]
pub struct HomeTemplate {
    pub company_name: String,
    pub city: String,
    pub hero_title: String,
    pub hero_subtitle: String,
    pub policy_text: String,
    pub wa_link: String,
    pub services: Vec<Service>,
}

#[derive(Template)]
#[template(path = "public/service.html")]
pub struct ServiceTemplate {
    pub company_name: String,
    pub policy_text: String,
    pub wa_link: String,
    pub service: Service,
    /// El cuerpo se escribe con lineas en blanco entre parrafos.
    pub paragraphs: Vec<String>,
}

pub fn build_home(cache: &SiteCache) -> HomeTemplate {
    let settings = cache.settings.as_ref();
    HomeTemplate {
        company_name: settings.map_or(FALLBACK_COMPANY.into(), |s| s.company_name.clone()),
        city: settings.map(|s| s.city.clone()).unwrap_or_default(),
        hero_title: settings.map(|s| s.hero_title.clone()).unwrap_or_default(),
        hero_subtitle: settings.map(|s| s.hero_subtitle.clone()).unwrap_or_default(),
        policy_text: settings.map(|s| s.data_policy_text.clone()).unwrap_or_default(),
        wa_link: cache.whatsapp_link(),
        services: cache.services.clone(),
    }
}

pub fn build_service(cache: &SiteCache, slug: &str) -> Option<ServiceTemplate> {
    let service = cache.service_by_slug(slug)?.clone();
    let paragraphs = service
        .body
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    let settings = cache.settings.as_ref();
    Some(ServiceTemplate {
        company_name: settings.map_or(FALLBACK_COMPANY.into(), |s| s.company_name.clone()),
        policy_text: settings.map(|s| s.data_policy_text.clone()).unwrap_or_default(),
        wa_link: cache.whatsapp_link(),
        service,
        paragraphs,
    })
}

pub async fn home(State(state): State<AppState>) -> AppResult<Html<String>> {
    let cache = state.cache.snapshot().await;
    Ok(Html(build_home(&cache).render()?))
}

pub async fn service_detail(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> AppResult<Html<String>> {
    let cache = state.cache.snapshot().await;
    let page = build_service(&cache, &slug).ok_or(AppError::NotFound)?;
    Ok(Html(page.render()?))
}

pub async fn not_found() -> (StatusCode, &'static str) {
    (StatusCode::NOT_FOUND, "Pagina no encontrada")
}

pub async fn healthz() -> &'static str {
    "ok"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::SiteSettings;
    use serde_json::json;
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn cache() -> SiteCache {
        SiteCache {
            settings: Some(SiteSettings {
                id: 1,
                company_name: "SYSCORE S.A.S.".into(),
                whatsapp_number: "573184705573".into(),
                whatsapp_default_message: "Hola, quiero información".into(),
                address: String::new(),
                email: "comercial@syscore.co".into(),
                city: "Cali, Valle del Cauca, Colombia".into(),
                social_links: json!({}),
                hero_title: "Lo que se instala. Lo que se programa.".into(),
                hero_subtitle: "Software a medida e infraestructura TI.".into(),
                data_policy_text: "Autorizo el tratamiento de mis datos.".into(),
                updated_at: OffsetDateTime::UNIX_EPOCH,
            }),
            services: vec![Service {
                id: Uuid::new_v4(),
                title: "Desarrollo de software a medida".into(),
                slug: "desarrollo-de-software".into(),
                summary: "Sistemas a la medida.".into(),
                body: "Primer parrafo.\n\nSegundo <parrafo>.".into(),
                icon: None,
                image_url: None,
                is_featured: true,
                sort_order: 1,
                is_active: true,
                seo_title: Some("Software a medida en Cali".into()),
                seo_description: Some("Descripcion SEO.".into()),
                updated_at: OffsetDateTime::UNIX_EPOCH,
            }],
            sections: vec![],
        }
    }

    #[test]
    fn home_renders_content_from_cache() {
        let html = build_home(&cache()).render().unwrap();
        assert!(html.contains("Lo que se instala. Lo que se programa."));
        assert!(html.contains("/servicios/desarrollo-de-software"));
        assert!(html.contains("https://wa.me/573184705573?text="));
        // La autorizacion de datos nunca va premarcada.
        assert!(!html.contains("checked"));
    }

    #[test]
    fn home_renders_even_with_empty_cache() {
        let html = build_home(&SiteCache::default()).render().unwrap();
        assert!(html.contains("SYSCORE S.A.S."));
    }

    #[test]
    fn service_page_splits_paragraphs_and_escapes_html() {
        let page = build_service(&cache(), "desarrollo-de-software").unwrap();
        assert_eq!(page.paragraphs.len(), 2);
        let html = page.render().unwrap();
        assert!(html.contains("Segundo &#60;parrafo&#62;.") || html.contains("Segundo &lt;parrafo&gt;."));
        assert!(!html.contains("<parrafo>"));
    }

    #[test]
    fn unknown_slug_is_none() {
        assert!(build_service(&cache(), "no-existe").is_none());
    }
}
