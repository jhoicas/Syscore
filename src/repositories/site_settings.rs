use crate::models::SiteSettings;
use sqlx::PgPool;

macro_rules! cols {
    () => {
        "id, company_name, whatsapp_number, whatsapp_default_message, address, email, \
                    city, social_links, hero_title, hero_subtitle, data_policy_text, updated_at"
    };
}

pub async fn get(pool: &PgPool) -> sqlx::Result<Option<SiteSettings>> {
    sqlx::query_as(concat!("select ", cols!(), " from public.site_settings where id = 1"))
        .fetch_optional(pool)
        .await
}

pub async fn update(pool: &PgPool, s: &SiteSettings) -> sqlx::Result<u64> {
    Ok(sqlx::query(
        "update public.site_settings set company_name=$1, whatsapp_number=$2, \
         whatsapp_default_message=$3, address=$4, email=$5, city=$6, social_links=$7, \
         hero_title=$8, hero_subtitle=$9, data_policy_text=$10 where id = 1",
    )
    .bind(&s.company_name)
    .bind(&s.whatsapp_number)
    .bind(&s.whatsapp_default_message)
    .bind(&s.address)
    .bind(&s.email)
    .bind(&s.city)
    .bind(&s.social_links)
    .bind(&s.hero_title)
    .bind(&s.hero_subtitle)
    .bind(&s.data_policy_text)
    .execute(pool)
    .await?
    .rows_affected())
}
