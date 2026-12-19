use crate::models::PageSection;
use sqlx::PgPool;
use uuid::Uuid;

macro_rules! cols {
    () => {
        "id, section_key, title, subtitle, body, cta_label, cta_url, image_url, \
                    sort_order, is_active, updated_at"
    };
}

#[derive(Clone, Debug)]
pub struct PageSectionInput {
    pub section_key: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub body: String,
    pub cta_label: Option<String>,
    pub cta_url: Option<String>,
    pub image_url: Option<String>,
    pub sort_order: i32,
    pub is_active: bool,
}

pub async fn list_active(pool: &PgPool) -> sqlx::Result<Vec<PageSection>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.page_sections where is_active order by sort_order"))
        .fetch_all(pool)
        .await
}

pub async fn list_all(pool: &PgPool) -> sqlx::Result<Vec<PageSection>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.page_sections order by sort_order"))
        .fetch_all(pool)
        .await
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<PageSection>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.page_sections where id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn create(pool: &PgPool, i: &PageSectionInput) -> sqlx::Result<PageSection> {
    sqlx::query_as(concat!("insert into public.page_sections (section_key, title, subtitle, body, cta_label, cta_url, \
         image_url, sort_order, is_active) values ($1,$2,$3,$4,$5,$6,$7,$8,$9) returning ", cols!(), ""
    ))
    .bind(&i.section_key).bind(&i.title).bind(&i.subtitle).bind(&i.body).bind(&i.cta_label)
    .bind(&i.cta_url).bind(&i.image_url).bind(i.sort_order).bind(i.is_active)
    .fetch_one(pool)
    .await
}

pub async fn update(pool: &PgPool, id: Uuid, i: &PageSectionInput) -> sqlx::Result<u64> {
    Ok(sqlx::query(
        "update public.page_sections set section_key=$2, title=$3, subtitle=$4, body=$5, cta_label=$6, \
         cta_url=$7, image_url=$8, sort_order=$9, is_active=$10 where id=$1",
    )
    .bind(id).bind(&i.section_key).bind(&i.title).bind(&i.subtitle).bind(&i.body).bind(&i.cta_label)
    .bind(&i.cta_url).bind(&i.image_url).bind(i.sort_order).bind(i.is_active)
    .execute(pool)
    .await?
    .rows_affected())
}

pub async fn delete(pool: &PgPool, id: Uuid) -> sqlx::Result<u64> {
    Ok(sqlx::query("delete from public.page_sections where id = $1")
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected())
}

pub async fn set_active(pool: &PgPool, id: Uuid, is_active: bool) -> sqlx::Result<Option<PageSection>> {
    sqlx::query_as(concat!("update public.page_sections set is_active = $2 where id = $1 returning ", cols!(), ""))
        .bind(id)
        .bind(is_active)
        .fetch_optional(pool)
        .await
}

pub async fn set_sort_order(pool: &PgPool, id: Uuid, sort_order: i32) -> sqlx::Result<Option<PageSection>> {
    sqlx::query_as(concat!("update public.page_sections set sort_order = $2 where id = $1 returning ", cols!(), ""))
        .bind(id)
        .bind(sort_order)
        .fetch_optional(pool)
        .await
}
