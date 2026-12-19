//! Modelos de dominio que reflejan las tablas de `migrations/0001_init.sql`.
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Debug, FromRow, Serialize, Deserialize)]
pub struct SiteSettings {
    pub id: i16,
    pub company_name: String,
    pub whatsapp_number: String,
    pub whatsapp_default_message: String,
    pub address: String,
    pub email: String,
    pub city: String,
    pub social_links: serde_json::Value,
    pub hero_title: String,
    pub hero_subtitle: String,
    pub data_policy_text: String,
    pub updated_at: OffsetDateTime,
}

#[derive(Clone, Debug, FromRow, Serialize, Deserialize)]
pub struct Service {
    pub id: Uuid,
    pub title: String,
    pub slug: String,
    pub summary: String,
    pub body: String,
    pub icon: Option<String>,
    pub image_url: Option<String>,
    pub is_featured: bool,
    pub sort_order: i32,
    pub is_active: bool,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub updated_at: OffsetDateTime,
}

#[derive(Clone, Debug, FromRow, Serialize, Deserialize)]
pub struct PageSection {
    pub id: Uuid,
    pub section_key: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub body: String,
    pub cta_label: Option<String>,
    pub cta_url: Option<String>,
    pub image_url: Option<String>,
    pub sort_order: i32,
    pub is_active: bool,
    pub updated_at: OffsetDateTime,
}

impl PageSection {
    /// Si la seccion no define `cta_url`, el CTA usa el enlace de WhatsApp.
    pub fn cta_href<'a>(&'a self, whatsapp_link: &'a str) -> &'a str {
        match self.cta_url.as_deref().map(str::trim) {
            Some(url) if !url.is_empty() => url,
            _ => whatsapp_link,
        }
    }
}

#[derive(Clone, Debug, FromRow, Serialize, Deserialize)]
pub struct MediaAsset {
    pub id: Uuid,
    pub url: String,
    pub storage_path: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub alt_text: String,
    pub uploaded_by: Option<Uuid>,
    pub created_at: OffsetDateTime,
}

#[derive(Clone, Debug, FromRow, Serialize)]
pub struct Lead {
    pub id: Uuid,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub service_interest: Option<String>,
    pub message: Option<String>,
    pub status: String,
    pub consent_accepted: bool,
    pub consent_timestamp: OffsetDateTime,
    pub created_at: OffsetDateTime,
}

/// Diapositiva del carrusel de la portada (`migrations/0003_carousel_slides.sql`).
#[derive(Clone, Debug, FromRow, Serialize, Deserialize)]
pub struct CarouselSlide {
    pub id: Uuid,
    pub eyebrow: String,
    pub title: String,
    pub body: String,
    pub image_url: Option<String>,
    pub alt_text: String,
    pub cta_label: Option<String>,
    pub cta_url: Option<String>,
    pub sort_order: i32,
    pub is_active: bool,
    pub updated_at: OffsetDateTime,
}
