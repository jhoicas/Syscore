//! SEO dinamico desde la cache: sitemap.xml y robots.txt.
use crate::services::cache::SiteCache;
use crate::state::AppState;
use axum::{extract::State, http::header, response::IntoResponse};

pub fn build_sitemap(base_url: &str, cache: &SiteCache) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    xml.push_str(&format!("  <url><loc>{base_url}/</loc></url>\n"));
    // Los slugs cumplen ^[a-z0-9]+(-[a-z0-9]+)*$ (CHECK en la base): no necesitan escape XML.
    for service in &cache.services {
        xml.push_str(&format!("  <url><loc>{base_url}/servicios/{}</loc></url>\n", service.slug));
    }
    xml.push_str("</urlset>\n");
    xml
}

pub async fn sitemap(State(state): State<AppState>) -> impl IntoResponse {
    let cache = state.cache.snapshot().await;
    ([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], build_sitemap(&state.config.public_base_url, &cache))
}

pub async fn robots(State(state): State<AppState>) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        format!(
            "User-agent: *\nDisallow: /admin\nDisallow: /api\nSitemap: {}/sitemap.xml\n",
            state.config.public_base_url
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sitemap_always_lists_home() {
        let xml = build_sitemap("https://ejemplo.test", &SiteCache::default());
        assert!(xml.contains("<loc>https://ejemplo.test/</loc>"));
        assert!(xml.ends_with("</urlset>\n"));
    }
}
