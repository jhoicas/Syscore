use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

/// Fila tal cual esta en la base (el rol aun es texto).
#[derive(Clone, Debug, FromRow)]
pub struct AdminUserRow {
    pub id: Uuid,
    pub email: String,
    pub password_hash: String,
    pub full_name: String,
    pub role: String,
    pub is_active: bool,
    pub created_at: OffsetDateTime,
}

macro_rules! cols {
    () => {
        "id, email, password_hash, full_name, role, is_active, created_at"
    };
}

pub async fn find_by_email(pool: &PgPool, email: &str) -> sqlx::Result<Option<AdminUserRow>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.admin_users where email = $1"))
        .bind(email.trim().to_lowercase())
        .fetch_optional(pool)
        .await
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<AdminUserRow>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.admin_users where id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn list(pool: &PgPool) -> sqlx::Result<Vec<AdminUserRow>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.admin_users order by created_at"))
        .fetch_all(pool)
        .await
}

pub async fn create(
    pool: &PgPool,
    email: &str,
    password_hash: &str,
    full_name: &str,
    role: &str,
) -> sqlx::Result<AdminUserRow> {
    sqlx::query_as(concat!("insert into public.admin_users (email, password_hash, full_name, role) \
         values ($1, $2, $3, $4) returning ", cols!(), ""
    ))
    .bind(email.trim().to_lowercase())
    .bind(password_hash)
    .bind(full_name.trim())
    .bind(role)
    .fetch_one(pool)
    .await
}

pub async fn set_active(pool: &PgPool, id: Uuid, is_active: bool) -> sqlx::Result<u64> {
    Ok(sqlx::query("update public.admin_users set is_active = $2 where id = $1")
        .bind(id)
        .bind(is_active)
        .execute(pool)
        .await?
        .rows_affected())
}

pub async fn update_password_hash(pool: &PgPool, id: Uuid, password_hash: &str) -> sqlx::Result<u64> {
    Ok(sqlx::query("update public.admin_users set password_hash = $2 where id = $1")
        .bind(id)
        .bind(password_hash)
        .execute(pool)
        .await?
        .rows_affected())
}
