//! Autenticacion del CMS: axum-login + tower-sessions (almacen Postgres).
//! Cookies: HttpOnly, Secure, SameSite=Strict.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// Control total: usuarios, ajustes, contenido.
    Owner,
    /// Edita contenido; no gestiona usuarios ni ajustes sensibles.
    Editor,
}
// TODO: AdminUser, AuthnBackend (argon2), guardas por rol.
