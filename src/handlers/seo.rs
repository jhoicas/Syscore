//! SEO/GEO dinamico desde la cache: sitemap.xml, robots.txt y llms.txt.
use crate::services::cache::SiteCache;
use crate::services::seo::{canonical_url, AREA_CITIES, DISAMBIGUATION};
use crate::state::AppState;
use axum::{extract::State, http::header, response::IntoResponse};
use time::OffsetDateTime;

/// Rastreadores de IA abiertos de forma explicita. Cada grupo repite las rutas privadas:
/// un grupo propio reemplaza al de `*` en lugar de sumarse a el.
const AI_BOTS: [&str; 3] = ["GPTBot", "ClaudeBot", "PerplexityBot"];
const PRIVATE_PATHS: [&str; 2] = ["/admin", "/api/"];

fn lastmod(at: OffsetDateTime) -> String {
    format!("{:04}-{:02}-{:02}", at.year(), u8::from(at.month()), at.day())
}

pub fn build_sitemap(base_url: &str, cache: &SiteCache) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    let newest = cache.services.iter().map(|s| s.updated_at).chain(cache.settings.iter().map(|s| s.updated_at)).max();
    match newest {
        Some(at) => xml.push_str(&format!("  <url><loc>{}</loc><lastmod>{}</lastmod></url>\n", canonical_url(base_url, "/"), lastmod(at))),
        None => xml.push_str(&format!("  <url><loc>{}</loc></url>\n", canonical_url(base_url, "/"))),
    }
    // Los slugs cumplen ^[a-z0-9]+(-[a-z0-9]+)*$ (CHECK en la base): no necesitan escape XML.
    for service in &cache.services {
        xml.push_str(&format!(
            "  <url><loc>{}</loc><lastmod>{}</lastmod></url>\n",
            canonical_url(base_url, &service.slug),
            lastmod(service.updated_at)
        ));
    }
    xml.push_str(&format!("  <url><loc>{}</loc></url>\n", canonical_url(base_url, "politica-de-datos")));
    xml.push_str("</urlset>\n");
    xml
}

pub fn build_robots(base_url: &str) -> String {
    let rules = |agent: &str| {
        let mut group = format!("User-agent: {agent}\nAllow: /\n");
        for path in PRIVATE_PATHS {
            group.push_str(&format!("Disallow: {path}\n"));
        }
        group
    };
    let mut groups = vec![rules("*")];
    groups.extend(AI_BOTS.iter().map(|bot| rules(bot)));
    format!("{}\nSitemap: {base_url}/sitemap.xml\n", groups.join("\n"))
}

/// Resumen en Markdown para modelos de lenguaje (convencion llms.txt).
pub fn build_llms(base_url: &str, cache: &SiteCache) -> String {
    let (company, summary, email) = match &cache.settings {
        Some(s) => (s.company_name.as_str(), s.hero_subtitle.as_str(), s.email.as_str()),
        None => ("SYSCORE S.A.S.", "", ""),
    };
    let mut md = format!("# {company}\n\n> {summary}\n\n{DISAMBIGUATION}\n\n");
    md.push_str("## Servicios\n\n");
    for s in &cache.services {
        md.push_str(&format!("- [{}]({}): {}\n", s.title, canonical_url(base_url, &s.slug), s.summary));
    }
    md.push_str(&format!(
        "\n## Cobertura\n\n{}, en el Valle del Cauca, Colombia. En Cali: Granada, El Peñón, San Fernando y Ciudad Jardín. En Yumbo: Zona Industrial.\n",
        AREA_CITIES.join(", ")
    ));
    md.push_str("\n## Contacto\n\n");
    let wa = cache.whatsapp_link();
    if !wa.is_empty() {
        md.push_str(&format!("- WhatsApp: {wa}\n"));
    }
    if !email.is_empty() {
        md.push_str(&format!("- Correo: {email}\n"));
    }
    md.push_str(&format!("- Sitio: {}\n", canonical_url(base_url, "/")));
    md.push_str(&format!("- Política de tratamiento de datos: {}\n", canonical_url(base_url, "politica-de-datos")));
    md
}

pub async fn sitemap(State(state): State<AppState>) -> impl IntoResponse {
    let cache = state.cache.snapshot().await;
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], build_sitemap(&state.config.public_base_url, &cache))
}

pub async fn robots(State(state): State<AppState>) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], build_robots(&state.config.public_base_url))
}

pub async fn llms(State(state): State<AppState>) -> impl IntoResponse {
    let cache = state.cache.snapshot().await;
    ([(header::CONTENT_TYPE, "text/markdown; charset=utf-8")], build_llms(&state.config.public_base_url, &cache))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Service, SiteSettings};
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn cache(number: &str) -> SiteCache {
        SiteCache {
            settings: Some(SiteSettings {
                id: 1,
                company_name: "SYSCORE S.A.S.".into(),
                whatsapp_number: number.into(),
                whatsapp_default_message: "Hola".into(),
                address: String::new(),
                email: "comercial@syscore.co".into(),
                city: "Cali".into(),
                social_links: serde_json::json!({}),
                hero_title: "t".into(),
                hero_subtitle: "Software a medida.".into(),
                data_policy_text: "p".into(),
                updated_at: OffsetDateTime::UNIX_EPOCH,
            }),
            services: vec![Service {
                id: Uuid::new_v4(),
                title: "Desarrollo de software a medida".into(),
                slug: "desarrollo-de-software".into(),
                summary: "Sistemas a la medida.".into(),
                body: String::new(),
                icon: None,
                image_url: None,
                is_featured: true,
                sort_order: 1,
                is_active: true,
                seo_title: None,
                seo_description: None,
                updated_at: OffsetDateTime::UNIX_EPOCH,
            }],
            sections: vec![],
            slides: vec![],
        }
    }

    #[test]
    fn sitemap_always_lists_home() {
        let xml = build_sitemap("https://ejemplo.test", &SiteCache::default());
        assert!(xml.contains("<loc>https://ejemplo.test/</loc>"));
        assert!(xml.ends_with("</urlset>\n"));
    }

    #[test]
    fn sitemap_lists_canonical_service_urls_with_lastmod() {
        let xml = build_sitemap("https://ejemplo.test", &cache("57"));
        assert!(xml.contains("<loc>https://ejemplo.test/desarrollo-de-software</loc><lastmod>1970-01-01</lastmod>"), "{xml}");
        assert!(!xml.contains("/servicios/"));
    }

    #[test]
    fn robots_opens_ai_bots_and_keeps_private_paths_closed() {
        let txt = build_robots("https://ejemplo.test");
        for bot in AI_BOTS {
            let group = txt.split("\n\n").find(|g| g.starts_with(&format!("User-agent: {bot}"))).unwrap_or_else(|| panic!("falta {bot}"));
            assert!(group.contains("Allow: /\n") && group.contains("Disallow: /admin") && group.contains("Disallow: /api/"), "{group}");
        }
        assert!(txt.ends_with("Sitemap: https://ejemplo.test/sitemap.xml\n"));
    }

    #[test]
    fn llms_summarizes_company_services_coverage_and_whatsapp() {
        let md = build_llms("https://ejemplo.test", &cache("573184705573"));
        assert!(md.starts_with("# SYSCORE S.A.S.\n\n> Software a medida."));
        assert!(md.contains("[Desarrollo de software a medida](https://ejemplo.test/desarrollo-de-software)"));
        assert!(md.contains("Cali, Yumbo, Palmira, Jamundí"));
        assert!(md.contains("https://wa.me/573184705573"));
        assert!(md.contains("Ecuador"));
    }
}
