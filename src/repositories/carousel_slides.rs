use crate::models::CarouselSlide;
use sqlx::PgPool;
use uuid::Uuid;

macro_rules! cols {
    () => {
        "id, eyebrow, title, body, image_url, alt_text, cta_label, cta_url, sort_order, is_active, updated_at"
    };
}

#[derive(Clone, Debug)]
pub struct CarouselSlideInput {
    pub eyebrow: String,
    pub title: String,
    pub body: String,
    pub image_url: Option<String>,
    pub alt_text: String,
    pub cta_label: Option<String>,
    pub cta_url: Option<String>,
    pub sort_order: i32,
    pub is_active: bool,
}

/// Solo activas, en el orden del carrusel (desempate por titulo para que sea estable).
pub async fn list_active(pool: &PgPool) -> sqlx::Result<Vec<CarouselSlide>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.carousel_slides where is_active order by sort_order, title"))
        .fetch_all(pool)
        .await
}

pub async fn list_all(pool: &PgPool) -> sqlx::Result<Vec<CarouselSlide>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.carousel_slides order by sort_order, title"))
        .fetch_all(pool)
        .await
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<CarouselSlide>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.carousel_slides where id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn create(pool: &PgPool, i: &CarouselSlideInput) -> sqlx::Result<CarouselSlide> {
    sqlx::query_as(concat!(
        "insert into public.carousel_slides (eyebrow, title, body, image_url, alt_text, cta_label, cta_url, \
         sort_order, is_active) values ($1,$2,$3,$4,$5,$6,$7,$8,$9) returning ",
        cols!()
    ))
    .bind(&i.eyebrow).bind(&i.title).bind(&i.body).bind(&i.image_url).bind(&i.alt_text)
    .bind(&i.cta_label).bind(&i.cta_url).bind(i.sort_order).bind(i.is_active)
    .fetch_one(pool)
    .await
}

pub async fn update(pool: &PgPool, id: Uuid, i: &CarouselSlideInput) -> sqlx::Result<u64> {
    Ok(sqlx::query(
        "update public.carousel_slides set eyebrow=$2, title=$3, body=$4, image_url=$5, alt_text=$6, \
         cta_label=$7, cta_url=$8, sort_order=$9, is_active=$10 where id=$1",
    )
    .bind(id).bind(&i.eyebrow).bind(&i.title).bind(&i.body).bind(&i.image_url).bind(&i.alt_text)
    .bind(&i.cta_label).bind(&i.cta_url).bind(i.sort_order).bind(i.is_active)
    .execute(pool)
    .await?
    .rows_affected())
}

pub async fn delete(pool: &PgPool, id: Uuid) -> sqlx::Result<u64> {
    Ok(sqlx::query("delete from public.carousel_slides where id = $1")
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected())
}

pub async fn set_active(pool: &PgPool, id: Uuid, is_active: bool) -> sqlx::Result<Option<CarouselSlide>> {
    sqlx::query_as(concat!("update public.carousel_slides set is_active = $2 where id = $1 returning ", cols!()))
        .bind(id)
        .bind(is_active)
        .fetch_optional(pool)
        .await
}

pub async fn set_sort_order(pool: &PgPool, id: Uuid, sort_order: i32) -> sqlx::Result<Option<CarouselSlide>> {
    sqlx::query_as(concat!("update public.carousel_slides set sort_order = $2 where id = $1 returning ", cols!()))
        .bind(id)
        .bind(sort_order)
        .fetch_optional(pool)
        .await
}

/// Reasigna `sort_order` (10, 20, 30...) segun el orden de `ids`, en una sola transaccion.
pub async fn renumber(pool: &PgPool, ids: &[Uuid]) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    for (i, id) in ids.iter().enumerate() {
        sqlx::query("update public.carousel_slides set sort_order = $2 where id = $1")
            .bind(id)
            .bind(((i + 1) * 10) as i32)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}
