use crate::models::Service;
use sqlx::PgPool;
use uuid::Uuid;

macro_rules! cols {
    () => {
        "id, title, slug, summary, body, icon, image_url, is_featured, sort_order, \
                    is_active, seo_title, seo_description, updated_at"
    };
}

/// Datos editables de un servicio (alta y edicion desde el CMS).
#[derive(Clone, Debug)]
pub struct ServiceInput {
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
}

pub async fn list_active(pool: &PgPool) -> sqlx::Result<Vec<Service>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.services where is_active order by sort_order, title"))
        .fetch_all(pool)
        .await
}

pub async fn list_all(pool: &PgPool) -> sqlx::Result<Vec<Service>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.services order by sort_order, title"))
        .fetch_all(pool)
        .await
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<Service>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.services where id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn create(pool: &PgPool, i: &ServiceInput) -> sqlx::Result<Service> {
    sqlx::query_as(concat!("insert into public.services (title, slug, summary, body, icon, image_url, is_featured, \
         sort_order, is_active, seo_title, seo_description) \
         values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) returning ", cols!(), ""
    ))
    .bind(&i.title).bind(&i.slug).bind(&i.summary).bind(&i.body).bind(&i.icon).bind(&i.image_url)
    .bind(i.is_featured).bind(i.sort_order).bind(i.is_active).bind(&i.seo_title).bind(&i.seo_description)
    .fetch_one(pool)
    .await
}

pub async fn update(pool: &PgPool, id: Uuid, i: &ServiceInput) -> sqlx::Result<u64> {
    Ok(sqlx::query(
        "update public.services set title=$2, slug=$3, summary=$4, body=$5, icon=$6, image_url=$7, \
         is_featured=$8, sort_order=$9, is_active=$10, seo_title=$11, seo_description=$12 where id=$1",
    )
    .bind(id).bind(&i.title).bind(&i.slug).bind(&i.summary).bind(&i.body).bind(&i.icon).bind(&i.image_url)
    .bind(i.is_featured).bind(i.sort_order).bind(i.is_active).bind(&i.seo_title).bind(&i.seo_description)
    .execute(pool)
    .await?
    .rows_affected())
}

pub async fn delete(pool: &PgPool, id: Uuid) -> sqlx::Result<u64> {
    Ok(sqlx::query("delete from public.services where id = $1")
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected())
}

pub async fn count_active(pool: &PgPool) -> sqlx::Result<i64> {
    sqlx::query_scalar("select count(*) from public.services where is_active").fetch_one(pool).await
}

pub async fn set_active(pool: &PgPool, id: Uuid, is_active: bool) -> sqlx::Result<Option<Service>> {
    sqlx::query_as(concat!("update public.services set is_active = $2 where id = $1 returning ", cols!(), ""))
        .bind(id)
        .bind(is_active)
        .fetch_optional(pool)
        .await
}

pub async fn set_sort_order(pool: &PgPool, id: Uuid, sort_order: i32) -> sqlx::Result<Option<Service>> {
    sqlx::query_as(concat!("update public.services set sort_order = $2 where id = $1 returning ", cols!(), ""))
        .bind(id)
        .bind(sort_order)
        .fetch_optional(pool)
        .await
}
