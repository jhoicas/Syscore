use crate::models::Lead;
use crate::services::leads::NewLead;
use sqlx::PgPool;
use uuid::Uuid;

macro_rules! cols {
    () => {
        "id, full_name, email, phone, service_interest, message, status, \
                    consent_accepted, consent_timestamp, created_at"
    };
}

/// Guarda el lead con la autorizacion aceptada y su fecha (Ley 1581 de 2012).
/// `consent_accepted` es siempre true aqui: la validacion ya lo exigio y la base lo reafirma con un CHECK.
pub async fn insert(pool: &PgPool, lead: &NewLead) -> sqlx::Result<Lead> {
    sqlx::query_as(concat!("insert into public.leads (full_name, email, phone, service_interest, message, \
         consent_accepted, consent_timestamp) values ($1,$2,$3,$4,$5,true,now()) returning ", cols!(), ""
    ))
    .bind(&lead.full_name).bind(&lead.email).bind(&lead.phone)
    .bind(&lead.service_interest).bind(&lead.message)
    .fetch_one(pool)
    .await
}

pub async fn list(pool: &PgPool, limit: i64) -> sqlx::Result<Vec<Lead>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.leads order by created_at desc limit $1"))
        .bind(limit)
        .fetch_all(pool)
        .await
}

pub async fn list_filtered(pool: &PgPool, status: Option<&str>, limit: i64) -> sqlx::Result<Vec<Lead>> {
    sqlx::query_as(concat!(
        "select ", cols!(), " from public.leads where ($1::text is null or status = $1) \
         order by created_at desc limit $2"
    ))
    .bind(status)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<Lead>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.leads where id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn set_status(pool: &PgPool, id: Uuid, status: &str) -> sqlx::Result<Option<Lead>> {
    sqlx::query_as(concat!("update public.leads set status = $2 where id = $1 returning ", cols!(), ""))
        .bind(id)
        .bind(status)
        .fetch_optional(pool)
        .await
}

/// Cantidad de leads por estado: `(estado, total)`.
pub async fn counts_by_status(pool: &PgPool) -> sqlx::Result<Vec<(String, i64)>> {
    sqlx::query_as("select status, count(*) from public.leads group by status")
        .fetch_all(pool)
        .await
}
