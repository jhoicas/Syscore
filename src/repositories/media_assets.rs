use crate::models::MediaAsset;
use sqlx::PgPool;
use uuid::Uuid;

macro_rules! cols {
    () => {
        "id, url, storage_path, mime_type, size_bytes, alt_text, uploaded_by, created_at"
    };
}

pub async fn list(pool: &PgPool) -> sqlx::Result<Vec<MediaAsset>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.media_assets order by created_at desc"))
        .fetch_all(pool)
        .await
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<MediaAsset>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.media_assets where id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn insert(
    pool: &PgPool,
    url: &str,
    storage_path: &str,
    mime_type: &str,
    size_bytes: i64,
    alt_text: &str,
    uploaded_by: Option<Uuid>,
) -> sqlx::Result<MediaAsset> {
    sqlx::query_as(concat!("insert into public.media_assets (url, storage_path, mime_type, size_bytes, alt_text, uploaded_by) \
         values ($1,$2,$3,$4,$5,$6) returning ", cols!(), ""
    ))
    .bind(url).bind(storage_path).bind(mime_type).bind(size_bytes).bind(alt_text).bind(uploaded_by)
    .fetch_one(pool)
    .await
}

pub async fn delete(pool: &PgPool, id: Uuid) -> sqlx::Result<u64> {
    Ok(sqlx::query("delete from public.media_assets where id = $1")
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected())
}

pub async fn count(pool: &PgPool) -> sqlx::Result<i64> {
    sqlx::query_scalar("select count(*) from public.media_assets").fetch_one(pool).await
}

pub async fn update_alt(pool: &PgPool, id: Uuid, alt_text: &str) -> sqlx::Result<Option<MediaAsset>> {
    sqlx::query_as(concat!("update public.media_assets set alt_text = $2 where id = $1 returning ", cols!(), ""))
        .bind(id)
        .bind(alt_text)
        .fetch_optional(pool)
        .await
}

/// Titulos de servicios y secciones que usan esta URL como imagen (para no dejar enlaces rotos al borrar).
pub async fn used_by(pool: &PgPool, url: &str) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "select title from public.services where image_url = $1 \
         union all select title from public.page_sections where image_url = $1 \
         union all select title from public.carousel_slides where image_url = $1",
    )
    .bind(url)
    .fetch_all(pool)
    .await
}
