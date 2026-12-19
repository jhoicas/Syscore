//! Acceso a datos (SQLx, consultas en runtime: no exigen DATABASE_URL al compilar).
//! Un modulo por tabla; sin logica de negocio. No todas las consultas se usan
//! desde el panel todavia, de ahi el `allow(dead_code)`.
#![allow(dead_code)]

pub mod admin_users;
pub mod carousel_slides;
pub mod leads;
pub mod media_assets;
pub mod page_sections;
pub mod services;
pub mod site_settings;
