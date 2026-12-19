//! Acceso a datos (SQLx, consultas en runtime: no exigen DATABASE_URL al compilar).
//! Un modulo por tabla; sin logica de negocio. Las escrituras que usara el panel
//! (Prompt 4) ya estan listas, de ahi el `allow(dead_code)`.
#![allow(dead_code)]

pub mod admin_users;
pub mod leads;
pub mod media_assets;
pub mod page_sections;
pub mod services;
pub mod site_settings;
