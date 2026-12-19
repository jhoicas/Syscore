//! Configuracion leida del entorno (ver `.env.example`).
use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub supabase_url: String,
    /// Solo backend. Nunca exponer al navegador.
    pub supabase_service_role_key: String,
    pub supabase_bucket: String,
    pub session_secret: String,
    pub owner_email: String,
    pub owner_password: String,
    /// Cabecera con la IP real del cliente (detras de Cloudflare: cf-connecting-ip).
    pub client_ip_header: String,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> Result<Self, env::VarError> {
        Ok(Self {
            database_url: env::var("DATABASE_URL")?,
            supabase_url: env::var("SUPABASE_URL")?,
            supabase_service_role_key: env::var("SUPABASE_SERVICE_ROLE_KEY")?,
            supabase_bucket: env::var("SUPABASE_BUCKET").unwrap_or_else(|_| "syscore-media".into()),
            session_secret: env::var("SESSION_SECRET")?,
            owner_email: env::var("OWNER_EMAIL")?,
            owner_password: env::var("OWNER_PASSWORD")?,
            client_ip_header: env::var("CLIENT_IP_HEADER").unwrap_or_else(|_| "cf-connecting-ip".into()),
            port: env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080),
        })
    }
}
