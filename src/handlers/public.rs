//! Paginas publicas. Todo se sirve desde la cache en memoria: cero consultas por visita.
use crate::error::{AppError, AppResult};
use crate::models::{CarouselSlide, PageSection, Service};
use crate::services::cache::SiteCache;
use crate::services::seo::{self, SeoMeta};
use crate::state::AppState;
use askama::Template;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{Html, Redirect},
};

const FALLBACK_COMPANY: &str = "SYSCORE S.A.S.";
/// Un solo rotulo de accion en todo el sitio.
const DEFAULT_CTA: &str = "Escribir por WhatsApp";
const DEFAULT_SECONDARY_CTA: &str = "Ver lo que se instala";
const DEFAULT_CAROUSEL_TITLE: &str = "Pilares de ingeniería";
const DEFAULT_CAROUSEL_LABEL: &str = "Lo que construimos y mantenemos";
const INFRA_SLUG: &str = "infraestructura-ti-redes";
const DEFAULT_LABEL_SITIO: &str = "En sitio";
const DEFAULT_LABEL_CODIGO: &str = "En código";
/// Servicios de instalacion fisica (columna "En sitio"). Los demas, salvo el destacado, van a "En código".
const ON_SITE_SLUGS: [&str; 3] = ["infraestructura-ti-redes", "seguridad-electronica-cctv", "equipos-empresariales"];

/// Enlace de navegacion o tarjeta de servicio: titulo, ruta canonica y WhatsApp contextual.
#[derive(Clone, Debug)]
pub struct ServiceItem {
    pub title: String,
    pub summary: String,
    pub href: String,
    pub wa_href: String,
}

#[derive(Clone, Debug, Default)]
pub struct Hero {
    pub title_left: String,
    pub title_right: String,
    pub side_left: String,
    pub side_right: String,
    pub image: Option<String>,
    pub cta_label: String,
    pub cta_href: String,
    /// CTA sobrio de la mitad "En sitio" (mismo peso visual que el verde de la otra mitad). Vacio = sin boton.
    pub secondary_label: String,
    pub secondary_href: String,
}

#[derive(Clone, Debug, Default)]
pub struct ServiceColumn {
    pub label: String,
    pub heading: String,
    pub items: Vec<ServiceItem>,
}

/// Servicio destacado (software a medida): cierra la columna derecha y anuncia el pico.
#[derive(Clone, Debug)]
pub struct NextService {
    pub title: String,
    pub text: String,
    pub href: String,
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub name: String,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Coverage {
    pub left_title: String,
    pub right_title: String,
    pub left_zones: Vec<Zone>,
    pub right_zones: Vec<Zone>,
    pub image_left: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Quiet {
    pub left: String,
    pub right: String,
}

/// Punto de lista del pico; `cue` es el progreso (0 a 1) en que el motor lo revela.
#[derive(Clone, Debug)]
pub struct Bullet {
    pub text: String,
    pub cue: String,
}

#[derive(Clone, Debug, Default)]
pub struct Peak {
    /// Frase en lenguaje de obra y su traduccion a codigo (las dos mitades del divisor).
    pub phrase: String,
    pub code: String,
    pub label: String,
    pub title: String,
    pub lede: String,
    pub bullets: Vec<Bullet>,
    pub cta_label: String,
    pub cta_href: String,
    pub image_phys: Option<String>,
    pub image_logic: Option<String>,
}

/// Boton opcional de una diapositiva: `external` abre en otra pestana (https:// y WhatsApp).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideCta {
    pub label: String,
    pub href: String,
    pub external: bool,
}

#[derive(Clone, Debug)]
pub struct SlideView {
    pub eyebrow: String,
    pub title: String,
    pub body: String,
    pub image: Option<String>,
    pub alt: String,
    pub cta: Option<SlideCta>,
}

#[derive(Clone, Debug, Default)]
pub struct Carousel {
    pub label: String,
    pub title: String,
    pub slides: Vec<SlideView>,
}

#[derive(Template)]
#[template(path = "public/home.html")]
pub struct HomeTemplate {
    pub seo: SeoMeta,
    pub company_name: String,
    pub city: String,
    pub email: String,
    pub nav: Vec<ServiceItem>,
    pub wa_link: String,
    pub cta_label: String,
    pub lead_interest: String,
    pub label_sitio: String,
    pub label_codigo: String,
    /// Metadato tecnico de cada mitad: titulos reales de sus servicios, en una linea.
    pub meta_sitio: String,
    pub meta_codigo: String,
    pub hero: Hero,
    pub services_left: ServiceColumn,
    pub services_right: ServiceColumn,
    pub next_service: Option<NextService>,
    pub coverage: Option<Coverage>,
    pub quiet: Option<Quiet>,
    pub peak: Option<Peak>,
    pub carousel: Option<Carousel>,
}

#[derive(Template)]
#[template(path = "public/service.html")]
pub struct ServiceTemplate {
    pub seo: SeoMeta,
    pub company_name: String,
    pub city: String,
    pub email: String,
    pub nav: Vec<ServiceItem>,
    pub wa_link: String,
    pub cta_label: String,
    pub lead_interest: String,
    pub service: Service,
    /// El cuerpo se escribe con lineas en blanco entre parrafos.
    pub paragraphs: Vec<String>,
    /// WhatsApp con el servicio como tema.
    pub service_wa: String,
    pub others: Vec<ServiceItem>,
    pub coverage_line: String,
}

#[derive(Template)]
#[template(path = "public/policy.html")]
pub struct PolicyTemplate {
    pub seo: SeoMeta,
    pub company_name: String,
    pub city: String,
    pub email: String,
    pub nav: Vec<ServiceItem>,
    pub wa_link: String,
    pub cta_label: String,
    pub paragraphs: Vec<String>,
}

fn company_name(cache: &SiteCache) -> String {
    cache.settings.as_ref().map_or(FALLBACK_COMPANY.into(), |s| s.company_name.clone())
}

fn nav(cache: &SiteCache) -> Vec<ServiceItem> {
    cache.services.iter().map(|s| service_item(cache, s)).collect()
}

fn service_item(cache: &SiteCache, s: &Service) -> ServiceItem {
    ServiceItem {
        title: s.title.clone(),
        summary: s.summary.clone(),
        href: format!("/{}", s.slug),
        wa_href: cache.whatsapp_link_for(&s.title),
    }
}

fn clean_opt(value: &Option<String>) -> Option<String> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

/// Una linea de texto por elemento, sin lineas vacias.
fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// Diapositiva lista para pintar. El boton lleva `cta_url` o, sin URL, WhatsApp con el titulo como tema.
fn slide_view(cache: &SiteCache, slide: &CarouselSlide) -> SlideView {
    let image = clean_opt(&slide.image_url).filter(|_| !slide.alt_text.trim().is_empty());
    let cta = clean_opt(&slide.cta_label).and_then(|label| {
        let href = match clean_opt(&slide.cta_url) {
            Some(url) => url,
            None => cache.whatsapp_link_for(&slide.title),
        };
        if href.is_empty() {
            return None;
        }
        let external = href.starts_with("https://");
        Some(SlideCta { label, href, external })
    });
    SlideView {
        eyebrow: slide.eyebrow.trim().to_string(),
        title: slide.title.trim().to_string(),
        body: slide.body.trim().to_string(),
        alt: if image.is_some() { slide.alt_text.trim().to_string() } else { String::new() },
        image,
        cta,
    }
}

/// El carrusel solo existe con al menos una diapositiva activa; su encabezado viene de la seccion `carrusel`.
fn carousel(cache: &SiteCache) -> Option<Carousel> {
    if cache.slides.is_empty() {
        return None;
    }
    let head = cache.section("carrusel");
    Some(Carousel {
        label: head.and_then(|s| clean_opt(&s.subtitle)).unwrap_or_else(|| DEFAULT_CAROUSEL_LABEL.into()),
        title: head.map(|s| s.title.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| DEFAULT_CAROUSEL_TITLE.into()),
        slides: cache.slides.iter().map(|s| slide_view(cache, s)).collect(),
    })
}

/// Titulos de una lista de servicios, separados por " · " (el CSS los recorta a una linea).
fn meta_line<'a>(titles: impl Iterator<Item = &'a str>) -> String {
    titles.collect::<Vec<_>>().join(" · ")
}

/// Parte un titular de dos frases ("Lo que se instala. Lo que se programa.") en sus dos mitades.
/// Si no hay dos frases, todo queda en la primera.
fn split_title(title: &str) -> (String, String) {
    let title = title.trim();
    match title.find(". ") {
        Some(i) => (title[..=i].trim().to_string(), title[i + 1..].trim().to_string()),
        None => (title.to_string(), String::new()),
    }
}

/// Los puntos aparecen en orden entre 0.50 y 0.71 (antes del boton, que entra en 0.78).
fn bullets(text: &str) -> Vec<Bullet> {
    let items = lines(text);
    let step = if items.is_empty() { 0.07 } else { (0.28 / items.len() as f64).min(0.07) };
    items
        .into_iter()
        .enumerate()
        .map(|(i, text)| Bullet { text, cue: format!("{:.2}", 0.5 + step * i as f64) })
        .collect()
}

fn zone(line: &str) -> Zone {
    match line.split_once(':') {
        Some((name, note)) => Zone { name: name.trim().to_string(), note: Some(note.trim().to_string()).filter(|n| !n.is_empty()) },
        None => Zone { name: line.trim().to_string(), note: None },
    }
}

/// Cobertura: la primera linea ("Cali: Granada, El Peñón...") lista los barrios de la columna izquierda;
/// las demas lineas ("Yumbo: Zona Industrial", "Palmira") son la columna derecha.
fn coverage(section: &PageSection) -> Coverage {
    let all = lines(&section.body);
    let (first, rest) = all.split_first().map_or((None, &[][..]), |(f, r)| (Some(f), r));
    let left_zones = first
        .map(|line| {
            let items = line.split_once(':').map_or(line.as_str(), |(_, items)| items);
            items.split(',').map(str::trim).filter(|i| !i.is_empty()).map(|name| Zone { name: name.to_string(), note: None }).collect()
        })
        .unwrap_or_default();
    Coverage {
        left_title: section.title.clone(),
        right_title: section.subtitle.clone().unwrap_or_default(),
        left_zones,
        right_zones: rest.iter().map(|l| zone(l)).collect(),
        image_left: clean_opt(&section.image_url),
    }
}

pub fn build_home(cache: &SiteCache, base_url: &str) -> HomeTemplate {
    let settings = cache.settings.as_ref();
    let wa_link = cache.whatsapp_link();
    let company = company_name(cache);
    let city = settings.map(|s| s.city.clone()).unwrap_or_default();

    // La seccion `hero` (si esta activa) manda sobre los textos de portada de `site_settings`.
    let hero = match cache.section("hero") {
        Some(sec) => {
            let (title_left, title_right) = split_title(&sec.title);
            Hero {
                title_left,
                title_right,
                side_left: sec.subtitle.clone().unwrap_or_default(),
                side_right: sec.body.clone(),
                image: clean_opt(&sec.image_url),
                cta_label: clean_opt(&sec.cta_label).unwrap_or_else(|| DEFAULT_CTA.into()),
                cta_href: sec.cta_href(&wa_link).to_string(),
                ..Default::default()
            }
        }
        None => {
            let (title_left, title_right) = split_title(settings.map_or("", |s| s.hero_title.as_str()));
            Hero {
                title_left,
                title_right,
                side_left: settings.map(|s| s.hero_subtitle.clone()).unwrap_or_default(),
                side_right: String::new(),
                image: None,
                cta_label: DEFAULT_CTA.into(),
                cta_href: wa_link.clone(),
                ..Default::default()
            }
        }
    };

    let sitio = cache.section("servicios_sitio");
    let codigo = cache.section("servicios_codigo");
    let label_sitio = sitio.and_then(|s| clean_opt(&s.subtitle)).unwrap_or_else(|| DEFAULT_LABEL_SITIO.into());
    let label_codigo = codigo.and_then(|s| clean_opt(&s.subtitle)).unwrap_or_else(|| DEFAULT_LABEL_CODIGO.into());

    let featured = cache.services.iter().find(|s| s.is_featured);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for s in cache.services.iter().filter(|s| !s.is_featured) {
        let item = service_item(cache, s);
        if ON_SITE_SLUGS.contains(&s.slug.as_str()) {
            left.push(item);
        } else {
            right.push(item);
        }
    }
    let meta_sitio = meta_line(left.iter().map(|i| i.title.as_str()));
    let meta_codigo = meta_line(featured.map(|f| f.title.as_str()).into_iter().chain(right.iter().map(|i| i.title.as_str())));
    let mut hero = hero;
    hero.secondary_label = clean_opt(&sitio.and_then(|s| s.cta_label.clone())).unwrap_or_else(|| DEFAULT_SECONDARY_CTA.into());
    hero.secondary_href = clean_opt(&sitio.and_then(|s| s.cta_url.clone())).unwrap_or_else(|| {
        if left.iter().any(|i| i.href == format!("/{INFRA_SLUG}")) {
            format!("/{INFRA_SLUG}")
        } else if left.is_empty() {
            String::new()
        } else {
            "#servicios".into()
        }
    });
    let next_service = featured.map(|f| NextService {
        title: f.title.clone(),
        text: codigo.map(|s| s.body.trim().to_string()).filter(|b| !b.is_empty()).unwrap_or_else(|| f.summary.clone()),
        href: format!("/{}", f.slug),
    });

    let peak = cache.section("software_pico").map(|sec| {
        let topic = featured.map_or(sec.title.as_str(), |f| f.title.as_str());
        let frase = cache.section("pico_frase");
        Peak {
            phrase: frase.map(|f| f.title.clone()).unwrap_or_default(),
            code: frase.and_then(|f| clean_opt(&f.subtitle)).unwrap_or_default(),
            label: label_codigo.clone(),
            title: sec.title.clone(),
            lede: sec.subtitle.clone().unwrap_or_default(),
            bullets: bullets(&sec.body),
            cta_label: clean_opt(&sec.cta_label).unwrap_or_else(|| DEFAULT_CTA.into()),
            cta_href: sec.cta_href(&cache.whatsapp_link_for(topic)).to_string(),
            image_phys: frase.and_then(|f| clean_opt(&f.image_url)),
            image_logic: clean_opt(&sec.image_url),
        }
    });

    let description = settings.map(|s| s.hero_subtitle.clone()).unwrap_or_default();
    let seo = SeoMeta {
        title: format!("{company} | Software a medida e infraestructura TI en Cali"),
        description,
        canonical: seo::canonical_url(base_url, "/"),
        og_type: "website",
        image: hero.image.as_deref().map(|i| seo::absolute_url(base_url, i)),
        site_name: company.clone(),
        json_ld: settings
            .map(|s| seo::to_script_json(&seo::organization_json_ld(base_url, s, &cache.services, hero.image.as_deref())))
            .unwrap_or_default(),
    };

    HomeTemplate {
        seo,
        company_name: company,
        city,
        email: settings.map(|s| s.email.clone()).unwrap_or_default(),
        nav: nav(cache),
        wa_link,
        cta_label: DEFAULT_CTA.into(),
        lead_interest: String::new(),
        label_sitio: label_sitio.clone(),
        label_codigo: label_codigo.clone(),
        meta_sitio,
        meta_codigo,
        hero,
        services_left: ServiceColumn {
            label: label_sitio,
            heading: sitio.map(|s| s.title.clone()).unwrap_or_default(),
            items: left,
        },
        services_right: ServiceColumn {
            label: label_codigo,
            heading: codigo.map(|s| s.title.clone()).unwrap_or_default(),
            items: right,
        },
        next_service,
        coverage: cache.section("cobertura").map(coverage),
        quiet: cache.section("silencio").map(|s| Quiet { left: s.title.clone(), right: s.subtitle.clone().unwrap_or_default() }),
        peak,
        carousel: carousel(cache),
    }
}

pub fn build_service(cache: &SiteCache, slug: &str, base_url: &str) -> Option<ServiceTemplate> {
    let service = cache.service_by_slug(slug)?.clone();
    let paragraphs = service
        .body
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    let settings = cache.settings.as_ref();
    let company = company_name(cache);
    let title = clean_opt(&service.seo_title).unwrap_or_else(|| format!("{} | {company}", service.title));
    let description = clean_opt(&service.seo_description).unwrap_or_else(|| service.summary.clone());
    let image = clean_opt(&service.image_url).map(|i| seo::absolute_url(base_url, &i));
    let seo = SeoMeta {
        title,
        description,
        canonical: seo::canonical_url(base_url, &service.slug),
        og_type: "article",
        image,
        site_name: company.clone(),
        json_ld: settings.map(|s| seo::to_script_json(&seo::service_json_ld(base_url, s, &service))).unwrap_or_default(),
    };
    let others = cache.services.iter().filter(|s| s.slug != service.slug).map(|s| service_item(cache, s)).collect();
    Some(ServiceTemplate {
        seo,
        company_name: company,
        city: settings.map(|s| s.city.clone()).unwrap_or_default(),
        email: settings.map(|s| s.email.clone()).unwrap_or_default(),
        nav: nav(cache),
        wa_link: cache.whatsapp_link_for(&service.title),
        cta_label: DEFAULT_CTA.into(),
        lead_interest: service.title.clone(),
        service_wa: cache.whatsapp_link_for(&service.title),
        service,
        paragraphs,
        others,
        coverage_line: format!("Atendemos en {}, Valle del Cauca, Colombia.", seo::AREA_CITIES.join(", ")),
    })
}

pub fn build_policy(cache: &SiteCache, base_url: &str) -> PolicyTemplate {
    let settings = cache.settings.as_ref();
    let company = company_name(cache);
    let text = settings.map(|s| s.data_policy_text.as_str()).unwrap_or_default();
    PolicyTemplate {
        seo: SeoMeta {
            title: format!("Política de tratamiento de datos | {company}"),
            description: format!("Cómo {company} trata los datos personales que recibe por el formulario de contacto, conforme a la Ley 1581 de 2012."),
            canonical: seo::canonical_url(base_url, "politica-de-datos"),
            og_type: "website",
            image: None,
            site_name: company.clone(),
            json_ld: String::new(),
        },
        company_name: company,
        city: settings.map(|s| s.city.clone()).unwrap_or_default(),
        email: settings.map(|s| s.email.clone()).unwrap_or_default(),
        nav: nav(cache),
        wa_link: cache.whatsapp_link(),
        cta_label: DEFAULT_CTA.into(),
        paragraphs: text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect(),
    }
}

pub async fn home(State(state): State<AppState>) -> AppResult<Html<String>> {
    let cache = state.cache.snapshot().await;
    Ok(Html(build_home(&cache, &state.config.public_base_url).render()?))
}

/// URL canonica de un servicio: `/{slug}` (por ejemplo `/desarrollo-de-software`).
pub async fn service_detail(State(state): State<AppState>, Path(slug): Path<String>) -> AppResult<Html<String>> {
    let cache = state.cache.snapshot().await;
    let page = build_service(&cache, &slug, &state.config.public_base_url).ok_or(AppError::NotFound)?;
    Ok(Html(page.render()?))
}

/// Las URLs antiguas `/servicios/{slug}` redirigen (301) a la canonica; una inexistente da 404.
pub async fn legacy_service_redirect(State(state): State<AppState>, Path(slug): Path<String>) -> AppResult<Redirect> {
    let cache = state.cache.snapshot().await;
    cache.service_by_slug(&slug).ok_or(AppError::NotFound)?;
    Ok(Redirect::permanent(&format!("/{slug}")))
}

pub async fn data_policy(State(state): State<AppState>) -> AppResult<Html<String>> {
    let cache = state.cache.snapshot().await;
    Ok(Html(build_policy(&cache, &state.config.public_base_url).render()?))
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
    use crate::models::{CarouselSlide, SiteSettings};
    use serde_json::json;
    use time::OffsetDateTime;
    use uuid::Uuid;

    const BASE: &str = "https://ejemplo.test";

    fn service(title: &str, slug: &str, order: i32, featured: bool) -> Service {
        Service {
            id: Uuid::new_v4(),
            title: title.into(),
            slug: slug.into(),
            summary: format!("Resumen de {title}."),
            body: "Primer parrafo.\n\nSegundo <parrafo>.".into(),
            icon: None,
            image_url: None,
            is_featured: featured,
            sort_order: order,
            is_active: true,
            seo_title: Some(format!("{title} en Cali")),
            seo_description: Some(format!("Descripcion SEO de {title}.")),
            updated_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    fn section(key: &str, title: &str, subtitle: Option<&str>, body: &str) -> PageSection {
        PageSection {
            id: Uuid::new_v4(),
            section_key: key.into(),
            title: title.into(),
            subtitle: subtitle.map(Into::into),
            body: body.into(),
            cta_label: None,
            cta_url: None,
            image_url: None,
            sort_order: 1,
            is_active: true,
            updated_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    fn slide(title: &str, order: i32) -> CarouselSlide {
        CarouselSlide {
            id: Uuid::new_v4(),
            eyebrow: "Infraestructura".into(),
            title: title.into(),
            body: "Cableado, redes y racks.".into(),
            image_url: None,
            alt_text: String::new(),
            cta_label: None,
            cta_url: None,
            sort_order: order,
            is_active: true,
            updated_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    pub fn cache() -> SiteCache {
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
                data_policy_text: "Autorizo el tratamiento.\n\nPuedo revocar.".into(),
                updated_at: OffsetDateTime::UNIX_EPOCH,
            }),
            services: vec![
                service("Desarrollo de software a medida", "desarrollo-de-software", 1, true),
                service("Soporte TI", "soporte-ti-mesa-de-ayuda", 2, false),
                service("Infraestructura TI y redes", "infraestructura-ti-redes", 3, false),
            ],
            slides: vec![],
            sections: vec![
                section("servicios_sitio", "Lo que se instala y se mantiene.", Some("En sitio"), ""),
                section("servicios_codigo", "Lo que se configura y se programa.", Some("En código"), "La pieza que no viene en ninguna caja."),
                section("cobertura", "Cali, barrio por barrio.", Some("Y el corredor industrial."), "Cali: Granada, El Peñón\nYumbo: Zona Industrial\nPalmira"),
                section("silencio", "Un rack bien armado no conoce su negocio.", Some("Su forma de trabajar no viene en ninguna caja."), ""),
                section("pico_frase", "Redes, cámaras y equipos funcionando.", Some("empresa.operar(redes);"), ""),
                section("software_pico", "Desarrollo de software a medida.", Some("Sistemas sobre las reglas de su empresa."), "Uno\nDos\nTres\nCuatro"),
            ],
        }
    }

    #[test]
    fn home_renders_content_from_cache() {
        let html = build_home(&cache(), BASE).render().unwrap();
        // Sin seccion `hero` manda site_settings, partido en dos titulares.
        assert!(html.contains(r#"<p class="sc-display hero__title" aria-hidden="true">Lo que se instala.</p>"#), "{html}");
        assert!(html.contains(r#"<h1 class="sr-only">Lo que se instala. Lo que se programa.</h1>"#), "{html}");
        // Enlaces a la URL canonica de cada servicio.
        assert!(html.contains(r#"href="/desarrollo-de-software""#));
        assert!(!html.contains("/servicios/"));
        assert!(html.contains("https://wa.me/573184705573?text="));
        // La autorizacion de datos nunca va premarcada y enlaza la politica.
        assert!(!html.contains("checked"));
        assert!(html.contains(r#"href="/politica-de-datos""#));
    }

    #[test]
    fn home_places_services_in_their_columns_and_featured_as_next() {
        let page = build_home(&cache(), BASE);
        assert_eq!(page.services_left.items.iter().map(|i| i.href.as_str()).collect::<Vec<_>>(), ["/infraestructura-ti-redes"]);
        assert_eq!(page.services_right.items.iter().map(|i| i.href.as_str()).collect::<Vec<_>>(), ["/soporte-ti-mesa-de-ayuda"]);
        let next = page.next_service.unwrap();
        assert_eq!((next.href.as_str(), next.text.as_str()), ("/desarrollo-de-software", "La pieza que no viene en ninguna caja."));
        // WhatsApp contextual por servicio, sobre el mismo numero.
        assert!(page.services_left.items[0].wa_href.contains("Me%20interesa%3A%20Infraestructura%20TI%20y%20redes"));
    }

    #[test]
    fn home_acts_follow_their_sections() {
        let page = build_home(&cache(), BASE);
        let cov = page.coverage.unwrap();
        assert_eq!(cov.left_zones.iter().map(|z| z.name.as_str()).collect::<Vec<_>>(), ["Granada", "El Peñón"]);
        assert_eq!(cov.right_zones[0].name, "Yumbo");
        assert_eq!(cov.right_zones[0].note.as_deref(), Some("Zona Industrial"));
        let peak = page.peak.unwrap();
        assert_eq!(peak.bullets.iter().map(|b| b.cue.as_str()).collect::<Vec<_>>(), ["0.50", "0.57", "0.64", "0.71"]);
        assert_eq!(peak.code, "empresa.operar(redes);");
        assert!(peak.cta_href.contains("Me%20interesa%3A%20Desarrollo%20de%20software%20a%20medida"));
    }

    #[test]
    fn inactive_sections_are_skipped_not_broken() {
        let mut c = cache();
        c.sections.retain(|s| s.section_key == "servicios_sitio");
        let html = build_home(&c, BASE).render().unwrap();
        assert!(!html.contains(r#"id="peak""#) && !html.contains(r#"id="cobertura""#) && !html.contains(r#"id="silencio""#));
        assert!(html.contains(r#"id="hero""#) && html.contains(r#"id="contacto""#));
    }

    #[test]
    fn hero_section_overrides_settings_and_its_cta_url_wins() {
        let mut c = cache();
        let mut hero = section("hero", "Uno. Dos.", Some("Izquierda"), "Derecha");
        hero.cta_label = Some("Escribir por WhatsApp".into());
        hero.cta_url = Some("/desarrollo-de-software".into());
        c.sections.push(hero);
        let page = build_home(&c, BASE);
        assert_eq!((page.hero.title_left.as_str(), page.hero.title_right.as_str()), ("Uno.", "Dos."));
        assert_eq!(page.hero.cta_href, "/desarrollo-de-software");
    }

    #[test]
    fn home_renders_even_with_empty_cache() {
        let page = build_home(&SiteCache::default(), BASE);
        let html = page.render().unwrap();
        assert!(html.contains("SYSCORE S.A.S."));
        assert!(!html.contains("wa.me"), "sin numero no hay enlace de WhatsApp");
    }

    #[test]
    fn home_head_carries_canonical_open_graph_and_organization_json_ld() {
        let html = build_home(&cache(), BASE).render().unwrap();
        assert!(html.contains(r#"<link rel="canonical" href="https://ejemplo.test/">"#));
        assert!(html.contains(r#"<meta property="og:url" content="https://ejemplo.test/">"#));
        assert!(html.contains(r#"<meta property="og:locale" content="es_CO">"#));
        assert!(html.contains(r#"type="application/ld+json""#));
        assert!(html.contains(r#""@type":"ProfessionalService""#));
        assert!(html.contains(r#""@id":"https://syscore.co/#organization""#));
        assert!(html.contains(r#""telephone":"+573184705573""#));
    }

    #[test]
    fn service_page_has_unique_meta_canonical_and_service_json_ld() {
        let page = build_service(&cache(), "desarrollo-de-software", BASE).unwrap();
        assert_eq!(page.paragraphs.len(), 2);
        let html = page.render().unwrap();
        assert!(html.contains("<title>Desarrollo de software a medida en Cali</title>"));
        assert!(html.contains(r#"<meta name="description" content="Descripcion SEO de Desarrollo de software a medida.">"#));
        assert!(html.contains(r#"<link rel="canonical" href="https://ejemplo.test/desarrollo-de-software">"#));
        assert!(html.contains(r#"<meta property="og:title" content="Desarrollo de software a medida en Cali">"#));
        assert!(html.contains(r#""@type":"Service""#));
        assert!(html.contains(r#""@id":"https://syscore.co/#organization""#));
        // El formulario trae el servicio como interes y la CTA es contextual.
        assert!(html.contains(r#"value="Desarrollo de software a medida""#));
        assert!(html.contains("Me%20interesa%3A%20Desarrollo%20de%20software%20a%20medida"));
    }

    #[test]
    fn service_page_escapes_html() {
        let html = build_service(&cache(), "desarrollo-de-software", BASE).unwrap().render().unwrap();
        assert!(html.contains("Segundo &#60;parrafo&#62;.") || html.contains("Segundo &lt;parrafo&gt;."));
        assert!(!html.contains("<parrafo>"));
    }

    #[test]
    fn service_without_seo_fields_falls_back_to_title_and_summary() {
        let mut c = cache();
        c.services[1].seo_title = None;
        c.services[1].seo_description = None;
        let page = build_service(&c, "soporte-ti-mesa-de-ayuda", BASE).unwrap();
        assert_eq!(page.seo.title, "Soporte TI | SYSCORE S.A.S.");
        assert_eq!(page.seo.description, "Resumen de Soporte TI.");
    }

    #[test]
    fn policy_page_renders_the_policy_text() {
        let html = build_policy(&cache(), BASE).render().unwrap();
        assert!(html.contains("<p>Autorizo el tratamiento.</p>") && html.contains("<p>Puedo revocar.</p>"));
        assert!(html.contains(r#"<link rel="canonical" href="https://ejemplo.test/politica-de-datos">"#));
    }

    #[test]
    fn unknown_slug_is_none() {
        assert!(build_service(&cache(), "no-existe", BASE).is_none());
    }

    #[test]
    fn title_split_and_coverage_parsing_edge_cases() {
        assert_eq!(split_title("Una sola frase"), ("Una sola frase".into(), String::new()));
        assert_eq!(split_title("A. B. C."), ("A.".into(), "B. C.".into()));
        let sec = section("cobertura", "I", None, "");
        let cov = coverage(&sec);
        assert!(cov.left_zones.is_empty() && cov.right_zones.is_empty());
    }

    #[test]
    fn carousel_is_hidden_without_active_slides() {
        let html = build_home(&cache(), BASE).render().unwrap();
        assert!(!html.contains("data-carousel") && !html.contains(r#"id="pilares""#));
    }

    #[test]
    fn carousel_renders_slides_in_order_with_image_alt_and_ctas() {
        let mut c = cache();
        let mut a = slide("Infraestructura TI y redes", 1);
        a.image_url = Some("https://x.supabase.co/rack.webp".into());
        a.alt_text = "Rack de servidores ordenado".into();
        a.cta_label = Some("Ver el servicio".into());
        a.cta_url = Some("/infraestructura-ti-redes".into());
        let mut b = slide("Desarrollo <b>a medida</b>", 2);
        b.cta_label = Some("Escribir por WhatsApp".into());
        let sin_boton = slide("Sin boton", 3);
        c.slides = vec![a, b, sin_boton];
        let html = build_home(&c, BASE).render().unwrap();

        assert!(html.contains(r#"id="pilares""#) && html.contains("data-carousel-track"));
        assert_eq!(html.matches(r#"class="slide""#).count(), 3);
        assert_eq!(html.matches("data-carousel-dot").count(), 3, "un indicador por diapositiva");
        assert!(html.contains("data-carousel-prev") && html.contains("data-carousel-next"));
        let pos = |t: &str| html.find(t).unwrap_or_else(|| panic!("falta {t}"));
        assert!(pos("Infraestructura TI y redes</h3>") < pos("Sin boton</h3>"));
        // Imagen con alt; CTA interno sin pestana nueva.
        assert!(html.contains(r#"alt="Rack de servidores ordenado""#));
        assert!(html.contains(r#"href="/infraestructura-ti-redes">Ver el servicio</a>"#));
        // Sin URL, el CTA abre WhatsApp con el titulo como tema; el texto del titulo se escapa.
        assert!(html.contains("https://wa.me/573184705573?text=") && html.contains("Desarrollo%20%3Cb%3Ea%20medida"));
        assert!(!html.contains("<b>a medida</b>"), "titulo escapado");
        // Encabezado por defecto cuando no existe la seccion `carrusel`.
        assert!(html.contains("Pilares de ingeniería"));
        // Sin imagen: placeholder sin <img>; sin etiqueta: no se inventa ninguna.
        assert_eq!(html.matches(r#"loading="lazy" decoding="async" draggable="false""#).count(), 1);
    }

    #[test]
    fn carousel_heading_comes_from_the_carrusel_section_and_has_no_inline_code() {
        let mut c = cache();
        c.slides = vec![slide("Uno", 1)];
        c.sections.push(section("carrusel", "Lo que sostenemos", Some("Pilares"), ""));
        let html = build_home(&c, BASE).render().unwrap();
        assert!(html.contains("Lo que sostenemos") && html.contains(">Pilares<"));
        let start = html.find(r#"id="pilares""#).unwrap();
        let end = start + html[start..].find("</section>").unwrap();
        let block = &html[start..end];
        assert!(!block.contains("<script") && !block.contains("javascript:") && !block.contains(" style="), "{block}");
        assert!(!block.split_whitespace().any(|w| w.starts_with("on") && w.contains('=')), "manejadores en linea: {block}");
    }

    #[test]
    fn slide_without_whatsapp_number_gets_no_cta() {
        let mut c = cache();
        c.settings.as_mut().unwrap().whatsapp_number = String::new();
        let mut s = slide("Uno", 1);
        s.cta_label = Some("Escribir por WhatsApp".into());
        assert!(slide_view(&c, &s).cta.is_none());
        s.cta_url = Some("https://ejemplo.co/x".into());
        let cta = slide_view(&c, &s).cta.unwrap();
        assert!(cta.external && cta.href == "https://ejemplo.co/x");
    }

    #[test]
    fn hero_halves_carry_titles_secondary_cta_and_service_meta() {
        let html = build_home(&cache(), BASE).render().unwrap();
        // CTA sobrio de "Lo que se instala": ruta del servicio de infraestructura.
        assert!(html.contains(r#"class="btn btn--ghost" href="/infraestructura-ti-redes">Ver lo que se instala</a>"#), "{html}");
        assert!(html.contains(r#"<p class="hero__meta">Infraestructura TI y redes</p>"#));
        assert!(html.contains(r#"class="topbar""#), "barra superior movil");
    }

    /// Con `SYSCORE_RENDER_DIR` deja la portada renderizada (con carrusel) para revisarla en el navegador.
    #[test]
    fn home_can_be_dumped_for_visual_review() {
        let Ok(dir) = std::env::var("SYSCORE_RENDER_DIR") else { return };
        let mut c = cache();
        for (i, t) in ["Desarrollo de software a medida", "Soporte TI y mesa de ayuda", "Infraestructura TI y redes", "Seguridad electrónica y CCTV", "Venta y alquiler de equipos", "Licenciamiento Microsoft 365"].iter().enumerate() {
            let mut sl = slide(t, i as i32);
            sl.cta_label = Some("Ver el servicio".into());
            sl.cta_url = Some("/infraestructura-ti-redes".into());
            c.slides.push(sl);
        }
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/index.html"), build_home(&c, BASE).render().unwrap()).unwrap();
    }
}
