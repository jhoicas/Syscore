//! Modelos de dominio que reflejan las tablas de `migrations/`.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SiteSetting {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Service {
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub sort_order: i32,
    pub published: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PageSection {
    pub page: String,
    pub key: String,
    pub body: String,
    pub sort_order: i32,
}
