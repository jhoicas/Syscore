//! Autenticacion y autorizacion del CMS: axum-login + tower-sessions (almacen Postgres).
//!
//! * Login con Argon2id; usuarios con `is_active = false` no entran y, si ya
//!   tenian sesion, la pierden en la siguiente peticion (`get_user` los descarta).
//! * Cookie de sesion: HttpOnly, SameSite=Strict, `Secure` configurable
//!   (`COOKIE_SECURE`, verdadero por defecto) y firmada con `SESSION_SECRET`.
//! * Roles: `owner` (todo, incluida la gestion de administradores) y `editor`
//!   (ajustes, servicios, secciones, media y leads; sin gestionar administradores).
pub mod password;

use crate::config::Config;
use crate::repositories::admin_users::{self, AdminUserRow};
use axum_login::{AuthManagerLayer, AuthManagerLayerBuilder, AuthUser, AuthnBackend, AuthzBackend, UserId};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::HashSet;
use std::fmt;
use tower_sessions::{
    cookie::{Key, SameSite},
    service::SignedCookie,
    session_store::ExpiredDeletion,
    Expiry, SessionManagerLayer,
};
use tower_sessions_sqlx_store::PostgresStore;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Roles y permisos
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    /// Control total: administradores, ajustes y contenido.
    Owner,
    /// Gestiona ajustes, servicios, secciones, media y leads; no crea ni desactiva administradores.
    Editor,
}

#[allow(clippy::enum_variant_names)] // "Manage" deja claro que son permisos de gestion
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    ManageUsers,
    ManageSettings,
    ManageServices,
    ManageSections,
    ManageMedia,
    ManageLeads,
}

const EDITOR_PERMISSIONS: [Permission; 5] = [
    Permission::ManageSettings,
    Permission::ManageServices,
    Permission::ManageSections,
    Permission::ManageMedia,
    Permission::ManageLeads,
];

impl Role {
    /// Interpreta el valor de la columna `role`. Un valor desconocido no da ningun rol.
    pub fn from_db(value: &str) -> Option<Role> {
        match value {
            "owner" => Some(Role::Owner),
            "editor" => Some(Role::Editor),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn as_db(self) -> &'static str {
        match self {
            Role::Owner => "owner",
            Role::Editor => "editor",
        }
    }

    pub fn permissions(self) -> HashSet<Permission> {
        let mut set: HashSet<Permission> = EDITOR_PERMISSIONS.into_iter().collect();
        if self == Role::Owner {
            set.insert(Permission::ManageUsers);
        }
        set
    }

    #[cfg(test)]
    pub fn can(self, permission: Permission) -> bool {
        self.permissions().contains(&permission)
    }
}

// ---------------------------------------------------------------------------
// Usuario
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct AdminUser {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub role: Role,
    password_hash: String,
}

impl fmt::Debug for AdminUser {
    // Nunca imprimir el hash en logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdminUser")
            .field("id", &self.id)
            .field("email", &self.email)
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

impl AdminUser {
    /// Solo usuarios activos y con un rol valido llegan a ser `AdminUser`.
    pub fn from_row(row: AdminUserRow) -> Option<Self> {
        if !row.is_active {
            return None;
        }
        Some(Self {
            id: row.id,
            email: row.email,
            full_name: row.full_name,
            role: Role::from_db(&row.role)?,
            password_hash: row.password_hash,
        })
    }
}

impl AuthUser for AdminUser {
    type Id = Uuid;

    fn id(&self) -> Uuid {
        self.id
    }

    /// Si cambia la contrasena, todas las sesiones abiertas dejan de ser validas.
    fn session_auth_hash(&self) -> &[u8] {
        self.password_hash.as_bytes()
    }
}

// ---------------------------------------------------------------------------
// Backend (AuthnBackend + AuthzBackend)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Credentials {
    pub email: String,
    pub password: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("base de datos: {0}")]
    Db(#[from] sqlx::Error),
    #[error("tarea de verificacion interrumpida")]
    Join,
}

#[derive(Clone)]
pub struct Backend {
    pool: PgPool,
    /// Solo pruebas: cuentas en memoria para ejercer las guardas de ruta sin base de datos.
    #[cfg(test)]
    test_users: std::sync::Arc<Vec<AdminUserRow>>,
}

impl Backend {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            #[cfg(test)]
            test_users: Default::default(),
        }
    }

    #[cfg(test)]
    pub fn with_test_users(mut self, users: Vec<AdminUserRow>) -> Self {
        self.test_users = std::sync::Arc::new(users);
        self
    }

    async fn row_by_email(&self, email: &str) -> Result<Option<AdminUserRow>, sqlx::Error> {
        #[cfg(test)]
        if let Some(row) = self.test_users.iter().find(|r| r.email == email.trim().to_lowercase()) {
            return Ok(Some(row.clone()));
        }
        admin_users::find_by_email(&self.pool, email).await
    }

    async fn row_by_id(&self, id: Uuid) -> Result<Option<AdminUserRow>, sqlx::Error> {
        #[cfg(test)]
        if let Some(row) = self.test_users.iter().find(|r| r.id == id) {
            return Ok(Some(row.clone()));
        }
        admin_users::find_by_id(&self.pool, id).await
    }
}

impl AuthnBackend for Backend {
    type User = AdminUser;
    type Credentials = Credentials;
    type Error = AuthError;

    async fn authenticate(&self, creds: Credentials) -> Result<Option<AdminUser>, AuthError> {
        let user = self.row_by_email(&creds.email).await?.and_then(AdminUser::from_row);

        // Se verifica SIEMPRE un hash (el real o uno descartable) para que
        // "correo inexistente", "usuario inactivo" y "contrasena incorrecta"
        // tarden lo mismo y respondan igual.
        let hash = user
            .as_ref()
            .map(|u| u.password_hash.clone())
            .unwrap_or_else(|| password::dummy_hash().to_string());
        let candidate = creds.password;
        let matches = tokio::task::spawn_blocking(move || password::verify_password(&candidate, &hash))
            .await
            .map_err(|_| AuthError::Join)?;

        Ok(user.filter(|_| matches))
    }

    async fn get_user(&self, user_id: &UserId<Self>) -> Result<Option<AdminUser>, AuthError> {
        // Re-lee la fila en cada peticion: una cuenta desactivada o con otro rol se nota de inmediato.
        Ok(self.row_by_id(*user_id).await?.and_then(AdminUser::from_row))
    }
}

impl AuthzBackend for Backend {
    type Permission = Permission;

    async fn get_user_permissions(&self, user: &AdminUser) -> Result<HashSet<Permission>, AuthError> {
        Ok(user.role.permissions())
    }
}

pub type AuthSession = axum_login::AuthSession<Backend>;

// ---------------------------------------------------------------------------
// Sesiones
// ---------------------------------------------------------------------------

pub const SESSION_COOKIE: &str = "syscore_sid";

/// Crea el almacen en Postgres (esquema `tower_sessions`, fuera de `public` y de la API REST)
/// y lanza la tarea que borra sesiones vencidas cada minuto.
pub async fn session_store(pool: &PgPool) -> Result<PostgresStore, sqlx::Error> {
    let store = PostgresStore::new(pool.clone());
    store.migrate().await?;
    let cleanup = store.clone();
    tokio::spawn(async move {
        if let Err(error) = cleanup.continuously_delete_expired(std::time::Duration::from_secs(60)).await {
            tracing::error!(%error, "fallo el borrado periodico de sesiones vencidas");
        }
    });
    Ok(store)
}

pub fn session_layer(store: PostgresStore, cfg: &Config) -> SessionManagerLayer<PostgresStore, SignedCookie> {
    SessionManagerLayer::new(store)
        .with_name(SESSION_COOKIE)
        .with_http_only(true)
        .with_same_site(SameSite::Strict)
        .with_secure(cfg.cookie_secure)
        .with_path("/")
        .with_expiry(Expiry::OnInactivity(time::Duration::hours(8)))
        .with_signed(Key::from(cfg.session_secret.as_bytes()))
}

pub fn auth_layer(
    store: PostgresStore,
    pool: PgPool,
    cfg: &Config,
) -> AuthManagerLayer<Backend, PostgresStore, SignedCookie> {
    AuthManagerLayerBuilder::new(Backend::new(pool), session_layer(store, cfg)).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;

    fn row(role: &str, active: bool) -> AdminUserRow {
        AdminUserRow {
            id: Uuid::new_v4(),
            email: "a@b.co".into(),
            password_hash: password::hash_password("x").unwrap(),
            full_name: "A".into(),
            role: role.into(),
            is_active: active,
            created_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn owner_can_manage_users_and_everything_else() {
        for p in [
            Permission::ManageUsers,
            Permission::ManageSettings,
            Permission::ManageServices,
            Permission::ManageSections,
            Permission::ManageMedia,
            Permission::ManageLeads,
        ] {
            assert!(Role::Owner.can(p), "owner debe poder {p:?}");
        }
    }

    #[test]
    fn editor_manages_content_but_not_admins() {
        assert!(!Role::Editor.can(Permission::ManageUsers));
        for p in EDITOR_PERMISSIONS {
            assert!(Role::Editor.can(p), "editor debe poder {p:?}");
        }
    }

    #[test]
    fn role_round_trips_with_database_text() {
        assert_eq!(Role::from_db("owner"), Some(Role::Owner));
        assert_eq!(Role::from_db("editor"), Some(Role::Editor));
        assert_eq!(Role::from_db("admin"), None);
        assert_eq!(Role::from_db(Role::Owner.as_db()), Some(Role::Owner));
    }

    #[test]
    fn inactive_users_are_rejected() {
        assert!(AdminUser::from_row(row("owner", false)).is_none());
        assert!(AdminUser::from_row(row("editor", true)).is_some());
    }

    #[test]
    fn unknown_role_is_rejected() {
        assert!(AdminUser::from_row(row("superuser", true)).is_none());
    }

    #[test]
    fn session_hash_follows_password_and_debug_hides_it() {
        let user = AdminUser::from_row(row("owner", true)).unwrap();
        assert_eq!(user.session_auth_hash(), user.password_hash.as_bytes());
        assert!(!format!("{user:?}").contains("argon2"));
    }
}
