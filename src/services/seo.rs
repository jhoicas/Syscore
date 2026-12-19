//! Metadatos SEO/GEO: JSON-LD (`ProfessionalService` y `Service`), Open Graph y URLs canonicas.
//! Todo se arma desde la cache en memoria; nada consulta la base.
use crate::models::{Service, SiteSettings};
use serde_json::{json, Value};

/// `@id` estable de la organizacion: no cambia aunque cambie el origen publico (staging, local).
pub const ORG_ID: &str = "https://syscore.co/#organization";

/// Municipios atendidos (el orden es el de presentacion).
pub const AREA_CITIES: [&str; 4] = ["Cali", "Yumbo", "Palmira", "Jamundí"];

/// Desambiguacion frente a la firma homonima de Ecuador. Sin datos de esa firma.
pub const DISAMBIGUATION: &str = "SYSCORE S.A.S. es una empresa colombiana con sede en Cali, Valle del Cauca, Colombia. No debe confundirse con la firma homónima de Ecuador.";

/// Datos que `templates/base.html` vuelca en `<head>`.
#[derive(Clone, Debug, Default)]
pub struct SeoMeta {
    pub title: String,
    pub description: String,
    pub canonical: String,
    /// `website` (portada) o `article` (servicio).
    pub og_type: &'static str,
    /// URL absoluta de la imagen para compartir (si hay).
    pub image: Option<String>,
    pub site_name: String,
    /// JSON-LD ya serializado y con `<` escapado: seguro dentro de `<script type="application/ld+json">`.
    pub json_ld: String,
}

pub fn canonical_url(base_url: &str, path: &str) -> String {
    if path.is_empty() || path == "/" {
        format!("{base_url}/")
    } else {
        format!("{base_url}/{}", path.trim_start_matches('/'))
    }
}

/// Convierte una ruta relativa de imagen en URL absoluta; las URLs completas pasan igual.
pub fn absolute_url(base_url: &str, url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        url.to_string()
    } else {
        format!("{base_url}/{}", url.trim_start_matches('/'))
    }
}

/// Serializa para incrustar en HTML: `<` va como `\u003c` para que `</script>` jamas cierre el bloque.
pub fn to_script_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default().replace('<', "\\u003c")
}

/// Telefono en formato E.164 (`+57...`) tomado de `whatsapp_number`; `None` si no hay digitos.
pub fn telephone(settings: &SiteSettings) -> Option<String> {
    let digits: String = settings.whatsapp_number.chars().filter(char::is_ascii_digit).collect();
    (!digits.is_empty()).then(|| format!("+{digits}"))
}

fn area_served() -> Value {
    let mut areas: Vec<Value> = AREA_CITIES.iter().map(|c| json!({"@type": "City", "name": c})).collect();
    areas.push(json!({"@type": "AdministrativeArea", "name": "Valle del Cauca"}));
    areas.push(json!({"@type": "Country", "name": "Colombia"}));
    Value::Array(areas)
}

fn same_as(settings: &SiteSettings) -> Vec<String> {
    settings
        .social_links
        .as_object()
        .map(|links| {
            links
                .values()
                .filter_map(Value::as_str)
                .filter(|url| url.starts_with("https://"))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// `ProfessionalService` (subtipo de `LocalBusiness`) para la portada.
pub fn organization_json_ld(base_url: &str, settings: &SiteSettings, services: &[Service], image: Option<&str>) -> Value {
    let mut address = json!({
        "@type": "PostalAddress",
        "addressLocality": "Cali",
        "addressRegion": "Valle del Cauca",
        "addressCountry": "CO",
    });
    if !settings.address.trim().is_empty() {
        address["streetAddress"] = json!(settings.address.trim());
    }
    let mut org = json!({
        "@context": "https://schema.org",
        "@type": "ProfessionalService",
        "@id": ORG_ID,
        "name": settings.company_name,
        "legalName": settings.company_name,
        "url": canonical_url(base_url, "/"),
        "description": settings.hero_subtitle,
        "disambiguatingDescription": DISAMBIGUATION,
        "address": address,
        "areaServed": area_served(),
        "inLanguage": "es-CO",
    });
    if let Some(phone) = telephone(settings) {
        org["telephone"] = json!(phone);
    }
    if !settings.email.trim().is_empty() {
        org["email"] = json!(settings.email.trim());
    }
    if let Some(image) = image {
        org["image"] = json!(absolute_url(base_url, image));
    }
    let links = same_as(settings);
    if !links.is_empty() {
        org["sameAs"] = json!(links);
    }
    if !services.is_empty() {
        let offers: Vec<Value> = services
            .iter()
            .map(|s| {
                json!({
                    "@type": "Offer",
                    "itemOffered": {
                        "@type": "Service",
                        "name": s.title,
                        "description": s.summary,
                        "url": canonical_url(base_url, &s.slug),
                    }
                })
            })
            .collect();
        org["hasOfferCatalog"] = json!({"@type": "OfferCatalog", "name": "Servicios", "itemListElement": offers});
    }
    org
}

/// `Service` de una pagina de servicio, con la organizacion como proveedor por `@id`.
pub fn service_json_ld(base_url: &str, settings: &SiteSettings, service: &Service) -> Value {
    let url = canonical_url(base_url, &service.slug);
    let description = service.seo_description.as_deref().filter(|d| !d.trim().is_empty()).unwrap_or(&service.summary);
    let mut provider = json!({
        "@type": "ProfessionalService",
        "@id": ORG_ID,
        "name": settings.company_name,
        "url": canonical_url(base_url, "/"),
        "disambiguatingDescription": DISAMBIGUATION,
    });
    if let Some(phone) = telephone(settings) {
        provider["telephone"] = json!(phone);
    }
    let mut node = json!({
        "@context": "https://schema.org",
        "@type": "Service",
        "@id": format!("{url}#service"),
        "name": service.title,
        "serviceType": service.title,
        "description": description,
        "url": url,
        "provider": provider,
        "areaServed": area_served(),
        "inLanguage": "es-CO",
    });
    if let Some(image) = service.image_url.as_deref().filter(|i| !i.trim().is_empty()) {
        node["image"] = json!(absolute_url(base_url, image));
    }
    node
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;
    use uuid::Uuid;

    pub fn settings(number: &str) -> SiteSettings {
        SiteSettings {
            id: 1,
            company_name: "SYSCORE S.A.S.".into(),
            whatsapp_number: number.into(),
            whatsapp_default_message: "Hola".into(),
            address: String::new(),
            email: "comercial@syscore.co".into(),
            city: "Cali, Valle del Cauca, Colombia".into(),
            social_links: json!({"linkedin": "https://linkedin.com/company/x", "x": "javascript:alert(1)"}),
            hero_title: "t".into(),
            hero_subtitle: "Software a medida.".into(),
            data_policy_text: "p".into(),
            updated_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    pub fn service(slug: &str) -> Service {
        Service {
            id: Uuid::new_v4(),
            title: "Desarrollo </script> de software".into(),
            slug: slug.into(),
            summary: "Resumen.".into(),
            body: String::new(),
            icon: None,
            image_url: Some("/static/images/x.jpg".into()),
            is_featured: true,
            sort_order: 1,
            is_active: true,
            seo_title: None,
            seo_description: Some("Descripcion SEO.".into()),
            updated_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn organization_has_stable_id_phone_and_area() {
        let v = organization_json_ld("https://syscore.co", &settings("573184705573"), &[service("desarrollo-de-software")], None);
        assert_eq!(v["@type"], "ProfessionalService");
        assert_eq!(v["@id"], ORG_ID);
        assert_eq!(v["telephone"], "+573184705573");
        let names: Vec<&str> = v["areaServed"].as_array().unwrap().iter().filter_map(|a| a["name"].as_str()).collect();
        assert_eq!(names, ["Cali", "Yumbo", "Palmira", "Jamundí", "Valle del Cauca", "Colombia"]);
        assert!(v["disambiguatingDescription"].as_str().unwrap().contains("Ecuador"));
        assert_eq!(v["address"]["addressCountry"], "CO");
        // Solo enlaces https en sameAs.
        assert_eq!(v["sameAs"], json!(["https://linkedin.com/company/x"]));
        assert_eq!(v["hasOfferCatalog"]["itemListElement"][0]["itemOffered"]["url"], "https://syscore.co/desarrollo-de-software");
    }

    #[test]
    fn organization_omits_phone_when_number_is_empty() {
        let v = organization_json_ld("https://syscore.co", &settings(""), &[], None);
        assert!(v.get("telephone").is_none());
        assert!(v.get("hasOfferCatalog").is_none());
    }

    #[test]
    fn service_node_points_to_the_organization() {
        let v = service_json_ld("https://syscore.co", &settings("573184705573"), &service("desarrollo-de-software"));
        assert_eq!(v["@type"], "Service");
        assert_eq!(v["provider"]["@id"], ORG_ID);
        assert_eq!(v["provider"]["telephone"], "+573184705573");
        assert_eq!(v["url"], "https://syscore.co/desarrollo-de-software");
        assert_eq!(v["description"], "Descripcion SEO.");
        assert_eq!(v["image"], "https://syscore.co/static/images/x.jpg");
    }

    #[test]
    fn script_json_never_closes_the_script_tag() {
        let v = service_json_ld("https://syscore.co", &settings("57"), &service("x"));
        let out = to_script_json(&v);
        assert!(!out.contains("</script"), "{out}");
        let back: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(back["name"], "Desarrollo </script> de software");
    }

    #[test]
    fn urls() {
        assert_eq!(canonical_url("https://a.co", "/"), "https://a.co/");
        assert_eq!(canonical_url("https://a.co", "x-y"), "https://a.co/x-y");
        assert_eq!(absolute_url("https://a.co", "https://cdn/x.png"), "https://cdn/x.png");
        assert_eq!(absolute_url("https://a.co", "/static/x.png"), "https://a.co/static/x.png");
    }
}
