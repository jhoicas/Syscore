//! Validacion de los formularios del panel. Funciones puras: devuelven los datos
//! limpios o la lista de mensajes que se muestran al usuario (en espanol).
use crate::models::SiteSettings;
use crate::repositories::{carousel_slides::CarouselSlideInput, page_sections::PageSectionInput, services::ServiceInput};
use serde::Deserialize;
use serde_json::{json, Map, Value};

pub type FormResult<T> = Result<T, Vec<String>>;

pub const MIN_PASSWORD_CHARS: usize = 12;
const MAX_PASSWORD_CHARS: usize = 128;

/// Redes sociales editables: (clave en `social_links`, rótulo).
pub const SOCIAL_NETWORKS: [(&str, &str); 6] = [
    ("facebook", "Facebook"),
    ("instagram", "Instagram"),
    ("linkedin", "LinkedIn"),
    ("youtube", "YouTube"),
    ("tiktok", "TikTok"),
    ("x", "X"),
];

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

fn clean(value: &str) -> String {
    value.trim().to_string()
}

fn optional(value: &str) -> Option<String> {
    let v = value.trim();
    (!v.is_empty()).then(|| v.to_string())
}

fn required(errors: &mut Vec<String>, label: &str, value: &str, max: usize) -> String {
    let v = clean(value);
    if v.is_empty() {
        errors.push(format!("{label} es obligatorio."));
    } else if v.chars().count() > max {
        errors.push(format!("{label} no puede pasar de {max} caracteres."));
    }
    v
}

fn max_len(errors: &mut Vec<String>, label: &str, value: &str, max: usize) {
    if value.chars().count() > max {
        errors.push(format!("{label} no puede pasar de {max} caracteres."));
    }
}

fn has_unsafe_chars(value: &str) -> bool {
    value.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '\\'))
}

/// Cualquier casilla HTML marcada llega como `on`; sin marcar, no llega.
pub fn checked(value: &Option<String>) -> bool {
    value.is_some()
}

fn parse_sort_order(errors: &mut Vec<String>, value: &str) -> i32 {
    let v = value.trim();
    if v.is_empty() {
        return 0;
    }
    match v.parse::<i32>() {
        Ok(n) if (0..=100_000).contains(&n) => n,
        _ => {
            errors.push("El orden debe ser un número entero entre 0 y 100000.".into());
            0
        }
    }
}

// ---------------------------------------------------------------------------
// WhatsApp, correo, URLs
// ---------------------------------------------------------------------------

/// Solo dígitos con código de país (ej. `573184705573`). Sin `+`, espacios ni guiones.
pub fn validate_whatsapp_number(value: &str) -> Result<String, String> {
    let v = value.trim();
    let ok = (8..=15).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit());
    if ok {
        Ok(v.to_string())
    } else {
        Err("El número de WhatsApp debe tener solo dígitos con código de país, sin +, espacios ni guiones (ejemplo: 573184705573).".into())
    }
}

/// Misma regla que la restriccion de la base: algo@dominio.ext sin espacios.
pub fn is_valid_email(value: &str) -> bool {
    let v = value.trim();
    if v.len() > 254 || v.chars().any(char::is_whitespace) {
        return false;
    }
    match v.split_once('@') {
        Some((user, domain)) => {
            !user.is_empty()
                && !domain.contains('@')
                && domain.split_once('.').is_some_and(|(host, tld)| !host.is_empty() && !tld.is_empty() && !domain.ends_with('.'))
        }
        None => false,
    }
}

/// URL de imagen: vacia (sin imagen), `https://...` o una ruta propia `/static/...`.
pub fn validate_image_url(value: &str) -> Result<Option<String>, String> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(None);
    }
    if v.len() > 2000 || has_unsafe_chars(v) {
        return Err("La URL de la imagen no es válida.".into());
    }
    let own_path = v.starts_with("/static/") && !v.contains("..");
    let https = v.strip_prefix("https://").is_some_and(has_host);
    if own_path || https {
        Ok(Some(v.to_string()))
    } else {
        Err("La URL de la imagen debe empezar por https:// o /static/. Elija una de la biblioteca o pegue una URL válida.".into())
    }
}

fn has_host(rest: &str) -> bool {
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty() && host.contains('.') && !host.starts_with('.') && !host.ends_with('.')
}

/// Enlace del botón CTA: `https://`, ruta propia, ancla, `mailto:` o `tel:`.
fn validate_cta_url(value: &str) -> Result<Option<String>, String> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(None);
    }
    let bad = || Err("La URL del botón no es válida. Use https://, una ruta que empiece por /, un ancla (#) o mailto:/tel:.".to_string());
    if v.len() > 2000 || has_unsafe_chars(v) {
        return bad();
    }
    let ok = v.strip_prefix("https://").is_some_and(has_host)
        || (v.starts_with('/') && !v.starts_with("//"))
        || (v.starts_with('#') && v.len() > 1)
        || (v.starts_with("mailto:") && v.len() > 7)
        || (v.starts_with("tel:") && v.len() > 4);
    if ok {
        Ok(Some(v.to_string()))
    } else {
        bad()
    }
}

/// Convierte un título en slug: minúsculas, sin tildes, guiones entre palabras.
pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for c in input.trim().chars().flat_map(char::to_lowercase) {
        let mapped = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c if c.is_ascii_alphanumeric() => c,
            _ => {
                pending_dash = !out.is_empty();
                continue;
            }
        };
        if pending_dash {
            out.push('-');
            pending_dash = false;
        }
        out.push(mapped);
    }
    out
}

/// Rutas que ya usa el sitio en la raiz: un servicio con ese slug quedaria inalcanzable.
const RESERVED_SLUGS: [&str; 8] = ["admin", "api", "static", "healthz", "servicios", "politica-de-datos", "sitemap", "robots"];

fn is_valid_slug(slug: &str) -> bool {
    !RESERVED_SLUGS.contains(&slug)
        && !slug.is_empty()
        && slug.split('-').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

fn is_valid_section_key(key: &str) -> bool {
    !key.is_empty()
        && key.split('_').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

// ---------------------------------------------------------------------------
// Ajustes del sitio
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SettingsForm {
    pub whatsapp_number: String,
    pub whatsapp_default_message: String,
    pub company_name: String,
    pub address: String,
    pub email: String,
    pub city: String,
    pub hero_title: String,
    pub hero_subtitle: String,
    pub data_policy_text: String,
    pub social_facebook: String,
    pub social_instagram: String,
    pub social_linkedin: String,
    pub social_youtube: String,
    pub social_tiktok: String,
    pub social_x: String,
}

impl SettingsForm {
    fn social(&self, key: &str) -> &str {
        match key {
            "facebook" => &self.social_facebook,
            "instagram" => &self.social_instagram,
            "linkedin" => &self.social_linkedin,
            "youtube" => &self.social_youtube,
            "tiktok" => &self.social_tiktok,
            "x" => &self.social_x,
            _ => "",
        }
    }

    /// Valida y arma los ajustes nuevos. Conserva las claves de `social_links` que el formulario no maneja.
    pub fn validate(&self, current: &SiteSettings) -> FormResult<SiteSettings> {
        let mut errors = Vec::new();
        let whatsapp_number = match validate_whatsapp_number(&self.whatsapp_number) {
            Ok(n) => n,
            Err(e) => {
                errors.push(e);
                String::new()
            }
        };
        let whatsapp_default_message = required(&mut errors, "El mensaje inicial de WhatsApp", &self.whatsapp_default_message, 500);
        let company_name = required(&mut errors, "El nombre de la empresa", &self.company_name, 200);
        let city = required(&mut errors, "La ciudad", &self.city, 100);
        let hero_title = required(&mut errors, "El título de portada", &self.hero_title, 200);
        let hero_subtitle = required(&mut errors, "El subtítulo de portada", &self.hero_subtitle, 400);
        let data_policy_text = required(&mut errors, "El texto de autorización de datos", &self.data_policy_text, 4000);
        let address = clean(&self.address);
        max_len(&mut errors, "La dirección", &address, 300);
        let email = clean(&self.email).to_lowercase();
        if !is_valid_email(&email) {
            errors.push("El correo de contacto no es válido.".into());
        }

        let mut links: Map<String, Value> = current.social_links.as_object().cloned().unwrap_or_default();
        for (key, label) in SOCIAL_NETWORKS {
            let url = self.social(key).trim();
            if url.is_empty() {
                links.remove(key);
            } else if url.len() > 300 || has_unsafe_chars(url) || !url.strip_prefix("https://").is_some_and(has_host) {
                errors.push(format!("El enlace de {label} debe ser una URL que empiece por https://."));
            } else {
                links.insert(key.to_string(), json!(url));
            }
        }

        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(SiteSettings {
            whatsapp_number,
            whatsapp_default_message,
            company_name,
            address,
            email,
            city,
            social_links: Value::Object(links),
            hero_title,
            hero_subtitle,
            data_policy_text,
            ..current.clone()
        })
    }
}

// ---------------------------------------------------------------------------
// Servicios
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ServiceForm {
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub body: String,
    pub icon: String,
    pub image_url: String,
    pub sort_order: String,
    pub is_active: Option<String>,
    pub is_featured: Option<String>,
    pub seo_title: String,
    pub seo_description: String,
}

impl ServiceForm {
    pub fn validate(&self) -> FormResult<ServiceInput> {
        let mut errors = Vec::new();
        let title = required(&mut errors, "El título", &self.title, 200);
        let slug = if self.slug.trim().is_empty() { slugify(&title) } else { clean(&self.slug) };
        if !is_valid_slug(&slug) || slug.len() > 120 {
            errors.push("La dirección (slug) solo admite minúsculas, números y guiones, por ejemplo desarrollo-de-software. Tampoco puede ser una ruta reservada del sitio (admin, api, static...).".into());
        }
        let summary = required(&mut errors, "El resumen", &self.summary, 400);
        let body = clean(&self.body);
        max_len(&mut errors, "El contenido", &body, 20_000);
        let icon = optional(&self.icon);
        if let Some(i) = &icon {
            max_len(&mut errors, "El ícono", i, 60);
        }
        let image_url = validate_image_url(&self.image_url).unwrap_or_else(|e| {
            errors.push(e);
            None
        });
        let sort_order = parse_sort_order(&mut errors, &self.sort_order);
        let seo_title = optional(&self.seo_title);
        if let Some(t) = &seo_title {
            max_len(&mut errors, "El título SEO", t, 120);
        }
        let seo_description = optional(&self.seo_description);
        if let Some(d) = &seo_description {
            max_len(&mut errors, "La descripción SEO", d, 320);
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(ServiceInput {
            title,
            slug,
            summary,
            body,
            icon,
            image_url,
            is_featured: checked(&self.is_featured),
            sort_order,
            is_active: checked(&self.is_active),
            seo_title,
            seo_description,
        })
    }
}

// ---------------------------------------------------------------------------
// Secciones de portada
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SectionForm {
    /// Solo se usa al crear; al editar se conserva la clave existente.
    pub section_key: String,
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub cta_label: String,
    pub cta_url: String,
    pub image_url: String,
    pub sort_order: String,
    pub is_active: Option<String>,
}

impl SectionForm {
    /// `existing_key`: `Some` al editar (la clave no cambia), `None` al crear.
    pub fn validate(&self, existing_key: Option<&str>) -> FormResult<PageSectionInput> {
        let mut errors = Vec::new();
        let section_key = match existing_key {
            Some(k) => k.to_string(),
            None => {
                let k = clean(&self.section_key);
                if !is_valid_section_key(&k) || k.len() > 60 {
                    errors.push("La clave solo admite minúsculas, números y guion bajo, por ejemplo acto_servicios.".into());
                }
                k
            }
        };
        let title = required(&mut errors, "El título", &self.title, 200);
        let subtitle = optional(&self.subtitle);
        if let Some(s) = &subtitle {
            max_len(&mut errors, "El subtítulo", s, 300);
        }
        let body = clean(&self.body);
        max_len(&mut errors, "El texto", &body, 4000);
        let cta_label = optional(&self.cta_label);
        if let Some(l) = &cta_label {
            max_len(&mut errors, "El rótulo del botón", l, 60);
        }
        let cta_url = validate_cta_url(&self.cta_url).unwrap_or_else(|e| {
            errors.push(e);
            None
        });
        if cta_url.is_some() && cta_label.is_none() {
            errors.push("Si define una URL para el botón, escriba también su rótulo.".into());
        }
        let image_url = validate_image_url(&self.image_url).unwrap_or_else(|e| {
            errors.push(e);
            None
        });
        let sort_order = parse_sort_order(&mut errors, &self.sort_order);
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(PageSectionInput {
            section_key,
            title,
            subtitle,
            body,
            cta_label,
            cta_url,
            image_url,
            sort_order,
            is_active: checked(&self.is_active),
        })
    }
}

// ---------------------------------------------------------------------------
// Carrusel de la portada
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SlideForm {
    pub eyebrow: String,
    pub title: String,
    pub body: String,
    pub image_url: String,
    pub alt_text: String,
    pub cta_label: String,
    pub cta_url: String,
    pub sort_order: String,
    pub is_active: Option<String>,
}

impl SlideForm {
    pub fn validate(&self) -> FormResult<CarouselSlideInput> {
        let mut errors = Vec::new();
        let eyebrow = clean(&self.eyebrow);
        max_len(&mut errors, "La etiqueta", &eyebrow, 40);
        let title = required(&mut errors, "El título", &self.title, 120);
        let body = clean(&self.body);
        max_len(&mut errors, "La descripción", &body, 400);
        let image_url = validate_image_url(&self.image_url).unwrap_or_else(|e| {
            errors.push(e);
            None
        });
        let alt_text = clean(&self.alt_text);
        max_len(&mut errors, "El texto alternativo", &alt_text, 200);
        if image_url.is_some() && alt_text.is_empty() {
            errors.push("El texto alternativo es obligatorio cuando la diapositiva tiene imagen.".into());
        }
        let cta_label = optional(&self.cta_label);
        if let Some(l) = &cta_label {
            max_len(&mut errors, "El rótulo del botón", l, 60);
        }
        let cta_url = validate_cta_url(&self.cta_url).unwrap_or_else(|e| {
            errors.push(e);
            None
        });
        if cta_url.is_some() && cta_label.is_none() {
            errors.push("Si define una URL para el botón, escriba también su rótulo.".into());
        }
        let sort_order = parse_sort_order(&mut errors, &self.sort_order);
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(CarouselSlideInput {
            eyebrow,
            title,
            body,
            // Sin imagen no hay texto alternativo que guardar.
            alt_text: if image_url.is_some() { alt_text } else { String::new() },
            image_url,
            cta_label,
            cta_url,
            sort_order,
            is_active: checked(&self.is_active),
        })
    }
}

// ---------------------------------------------------------------------------
// Administradores y leads
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
pub struct NewAdmin {
    pub email: String,
    pub full_name: String,
    pub role: &'static str,
    pub password: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct NewAdminForm {
    pub email: String,
    pub full_name: String,
    pub role: String,
    pub password: String,
}

/// Contraseña de al menos 12 caracteres (y un tope razonable para no regalar trabajo a Argon2).
pub fn validate_password(password: &str) -> Result<(), String> {
    let n = password.chars().count();
    if n < MIN_PASSWORD_CHARS {
        return Err(format!("La contraseña debe tener al menos {MIN_PASSWORD_CHARS} caracteres."));
    }
    if n > MAX_PASSWORD_CHARS {
        return Err(format!("La contraseña no puede pasar de {MAX_PASSWORD_CHARS} caracteres."));
    }
    Ok(())
}

impl NewAdminForm {
    pub fn validate(&self) -> FormResult<NewAdmin> {
        let mut errors = Vec::new();
        let email = clean(&self.email).to_lowercase();
        if !is_valid_email(&email) {
            errors.push("El correo no es válido.".into());
        }
        let full_name = required(&mut errors, "El nombre", &self.full_name, 200);
        let role = match self.role.trim() {
            "owner" => "owner",
            "editor" => "editor",
            _ => {
                errors.push("Elija el rol: Propietario o Editor.".into());
                "editor"
            }
        };
        if let Err(e) = validate_password(&self.password) {
            errors.push(e);
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(NewAdmin { email, full_name, role, password: self.password.clone() })
    }
}

pub const LEAD_STATUSES: [&str; 3] = ["nuevo", "contactado", "cerrado"];

pub fn parse_lead_status(value: &str) -> Option<&'static str> {
    LEAD_STATUSES.into_iter().find(|s| *s == value.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn current() -> SiteSettings {
        SiteSettings {
            id: 1,
            company_name: "SYSCORE S.A.S.".into(),
            whatsapp_number: "573184705573".into(),
            whatsapp_default_message: "Hola".into(),
            address: String::new(),
            email: "c@syscore.co".into(),
            city: "Cali".into(),
            social_links: json!({"otra": "https://otra.example/x"}),
            hero_title: "t".into(),
            hero_subtitle: "s".into(),
            data_policy_text: "p".into(),
            updated_at: time::OffsetDateTime::UNIX_EPOCH,
        }
    }

    fn settings_form() -> SettingsForm {
        SettingsForm {
            whatsapp_number: "573184705573".into(),
            whatsapp_default_message: "Hola, quiero informacion".into(),
            company_name: "SYSCORE S.A.S.".into(),
            email: "Comercial@Syscore.co".into(),
            city: "Cali".into(),
            hero_title: "Software a medida".into(),
            hero_subtitle: "Para empresas del Valle".into(),
            data_policy_text: "Autorizo el tratamiento de mis datos.".into(),
            ..Default::default()
        }
    }

    #[test]
    fn whatsapp_number_accepts_only_digits_with_country_code() {
        assert_eq!(validate_whatsapp_number(" 573184705573 ").unwrap(), "573184705573");
        for bad in ["", "+573184705573", "57 318 470 5573", "318-470-5573", "3184705", "5731847055731234", "57318abc5573", "٥٧٣١٨٤٧٠٥٥٧٣"] {
            assert!(validate_whatsapp_number(bad).is_err(), "{bad:?} debe rechazarse");
        }
    }

    #[test]
    fn settings_normalize_and_keep_unknown_social_keys() {
        let mut form = settings_form();
        form.social_instagram = "https://instagram.com/syscore".into();
        let s = form.validate(&current()).unwrap();
        assert_eq!(s.email, "comercial@syscore.co");
        assert_eq!(s.social_links["instagram"], "https://instagram.com/syscore");
        assert_eq!(s.social_links["otra"], "https://otra.example/x", "claves ajenas al formulario se conservan");
        assert_eq!(s.id, 1);
    }

    #[test]
    fn settings_reject_bad_input_and_report_every_problem() {
        let mut form = settings_form();
        form.whatsapp_number = "+57 318".into();
        form.email = "no-es-correo".into();
        form.company_name = "  ".into();
        form.social_facebook = "javascript:alert(1)".into();
        let errors = form.validate(&current()).unwrap_err();
        assert!(errors.len() >= 4, "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("WhatsApp")));
        assert!(errors.iter().any(|e| e.contains("Facebook")));
    }

    #[test]
    fn clearing_a_social_field_removes_the_link() {
        let mut base = current();
        base.social_links = json!({"facebook": "https://facebook.com/x"});
        let s = settings_form().validate(&base).unwrap();
        assert!(s.social_links.get("facebook").is_none());
    }

    #[test]
    fn slugify_handles_spanish_text() {
        assert_eq!(slugify("  Desarrollo de Software a Medida "), "desarrollo-de-software-a-medida");
        assert_eq!(slugify("Seguridad Electrónica / CCTV"), "seguridad-electronica-cctv");
        assert_eq!(slugify("Año Ñandú"), "ano-nandu");
        assert_eq!(slugify("¡¡¡"), "");
    }

    #[test]
    fn service_validation_derives_slug_and_checks_image_url() {
        let ok = ServiceForm {
            title: "Soporte ISO".into(),
            summary: "Resumen".into(),
            image_url: "https://x.supabase.co/storage/v1/object/public/syscore-media/uploads/2026/a.webp".into(),
            sort_order: "20".into(),
            is_active: Some("on".into()),
            ..Default::default()
        }
        .validate()
        .unwrap();
        assert_eq!(ok.slug, "soporte-iso");
        assert!(ok.is_active && !ok.is_featured);
        assert_eq!(ok.sort_order, 20);

        for bad_url in ["http://x.co/a.png", "javascript:alert(1)", "data:image/png;base64,AAA", "https://", "//evil.co/a.png", "/static/../etc"] {
            let r = ServiceForm { title: "T".into(), summary: "R".into(), image_url: bad_url.into(), ..Default::default() }.validate();
            assert!(r.is_err(), "{bad_url:?} debe rechazarse");
        }
        let own = ServiceForm { title: "T".into(), summary: "R".into(), image_url: "/static/images/a.webp".into(), ..Default::default() };
        assert!(own.validate().is_ok());
    }

    #[test]
    fn service_validation_rejects_bad_slug_order_and_seo_length() {
        let base = || ServiceForm { title: "T".into(), summary: "R".into(), ..Default::default() };
        assert!(ServiceForm { slug: "Con Espacios".into(), ..base() }.validate().is_err());
        assert!(ServiceForm { slug: "-malo-".into(), ..base() }.validate().is_err());
        assert!(ServiceForm { sort_order: "abc".into(), ..base() }.validate().is_err());
        assert!(ServiceForm { sort_order: "-1".into(), ..base() }.validate().is_err());
        assert!(ServiceForm { seo_description: "a".repeat(321), ..base() }.validate().is_err());
        assert!(ServiceForm { title: "".into(), ..base() }.validate().is_err());
        assert_eq!(base().validate().unwrap().sort_order, 0);
    }

    #[test]
    fn section_key_is_validated_on_create_and_frozen_on_edit() {
        let form = |key: &str| SectionForm { section_key: key.into(), title: "T".into(), ..Default::default() };
        assert_eq!(form("acto_servicios").validate(None).unwrap().section_key, "acto_servicios");
        assert!(form("Acto Servicios").validate(None).is_err());
        assert!(form("").validate(None).is_err());
        // Al editar se ignora lo que venga en el formulario.
        assert_eq!(form("otra_clave").validate(Some("hero")).unwrap().section_key, "hero");
    }

    #[test]
    fn reserved_root_routes_cannot_be_service_slugs() {
        for slug in ["admin", "api", "static", "politica-de-datos"] {
            let form = ServiceForm { title: "T".into(), summary: "S".into(), slug: slug.into(), ..Default::default() };
            assert!(form.validate().is_err(), "{slug} debe rechazarse");
        }
        let ok = ServiceForm { title: "T".into(), summary: "S".into(), slug: "desarrollo-de-software".into(), ..Default::default() };
        assert!(ok.validate().is_ok());
    }

    #[test]
    fn section_cta_rules() {
        let base = || SectionForm { title: "T".into(), ..Default::default() };
        assert!(SectionForm { cta_url: "https://wa.me/573184705573".into(), cta_label: "Escribir por WhatsApp".into(), ..base() }.validate(Some("k")).is_ok());
        assert!(SectionForm { cta_url: "/desarrollo-de-software".into(), cta_label: "Ver".into(), ..base() }.validate(Some("k")).is_ok());
        assert!(SectionForm { cta_url: "https://wa.me/1".into(), ..base() }.validate(Some("k")).is_err(), "URL sin rótulo");
        for bad in ["javascript:alert(1)", "//evil.co", "ftp://x.co", "http://x.co"] {
            let r = SectionForm { cta_url: bad.into(), cta_label: "x".into(), ..base() }.validate(Some("k"));
            assert!(r.is_err(), "{bad:?}");
        }
        assert!(base().validate(Some("k")).is_ok(), "botón opcional: sin URL ni rótulo");
    }

    #[test]
    fn new_admin_requires_12_char_password_and_valid_role() {
        let form = |pw: &str, role: &str| NewAdminForm {
            email: " Nuevo@Syscore.co ".into(),
            full_name: "Nuevo".into(),
            role: role.into(),
            password: pw.into(),
        };
        let ok = form("doce-caracteres", "editor").validate().unwrap();
        assert_eq!(ok.email, "nuevo@syscore.co");
        assert_eq!(ok.role, "editor");
        assert_eq!(form("exacto12chrs", "owner").validate().unwrap().role, "owner");
        assert!(form("once-chars1", "editor").validate().is_err());
        assert!(form("doce-caracteres", "admin").validate().is_err());
        assert!(form("doce-caracteres", "").validate().is_err());
        assert!(validate_password(&"x".repeat(129)).is_err());
        // Cuenta caracteres, no bytes: 12 letras con tilde son válidas.
        assert!(validate_password("ñññññññññññññ").is_ok());
    }

    #[test]
    fn email_format() {
        assert!(is_valid_email("a@b.co"));
        for bad in ["", "a@b", "@b.co", "a@@b.co", "a b@c.co", "a@b.", "a@.co"] {
            assert!(!is_valid_email(bad), "{bad:?}");
        }
    }

    #[test]
    fn lead_status_whitelist() {
        assert_eq!(parse_lead_status("nuevo"), Some("nuevo"));
        assert_eq!(parse_lead_status(" cerrado "), Some("cerrado"));
        assert_eq!(parse_lead_status("borrado'; --"), None);
    }

    fn slide_form() -> SlideForm {
        SlideForm {
            eyebrow: "Software".into(),
            title: "Desarrollo a medida".into(),
            body: "Sistemas sobre las reglas de su empresa.".into(),
            sort_order: "10".into(),
            is_active: Some("on".into()),
            ..Default::default()
        }
    }

    #[test]
    fn slide_accepts_a_minimal_valid_form() {
        let s = slide_form().validate().unwrap();
        assert_eq!((s.title.as_str(), s.sort_order, s.is_active), ("Desarrollo a medida", 10, true));
        assert!(s.image_url.is_none() && s.cta_url.is_none() && s.alt_text.is_empty());
    }

    #[test]
    fn slide_requires_title_and_alt_text_for_images() {
        let mut f = slide_form();
        f.title = "  ".into();
        f.image_url = "https://x.supabase.co/a.webp".into();
        let errors = f.validate().unwrap_err();
        assert!(errors.iter().any(|e| e.contains("título")), "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("alternativo")), "{errors:?}");
        f.title = "Ok".into();
        f.alt_text = "Rack de servidores".into();
        assert_eq!(f.validate().unwrap().alt_text, "Rack de servidores");
    }

    #[test]
    fn slide_rejects_bad_urls_limits_and_orphan_cta() {
        let mut f = slide_form();
        f.image_url = "javascript:alert(1)".into();
        f.cta_url = "ftp://x.co".into();
        f.eyebrow = "x".repeat(41);
        f.body = "y".repeat(401);
        f.sort_order = "-3".into();
        let errors = f.validate().unwrap_err();
        assert!(errors.len() >= 5, "{errors:?}");
        let mut f = slide_form();
        f.cta_url = "/desarrollo-de-software".into();
        assert!(f.validate().unwrap_err().iter().any(|e| e.contains("rótulo")));
        f.cta_label = "Ver el servicio".into();
        assert_eq!(f.validate().unwrap().cta_url.as_deref(), Some("/desarrollo-de-software"));
    }

    #[test]
    fn slide_without_image_drops_alt_text_and_inactive_when_unchecked() {
        let mut f = slide_form();
        f.alt_text = "sobrante".into();
        f.is_active = None;
        let s = f.validate().unwrap();
        assert!(s.alt_text.is_empty() && !s.is_active);
    }
}
