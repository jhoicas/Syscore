//! Configuracion leida del entorno (ver `.env.example`).
use std::env;

// Los campos supabase_* los consume Storage en el Prompt 4.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    /// Solo backend. Nunca exponer al navegador. Se usa desde el Prompt 4 (Storage).
    pub supabase_url: String,
    pub supabase_service_role_key: String,
    pub supabase_bucket: String,
    /// Material para derivar la clave que firma la cookie de sesion (minimo 64 bytes).
    pub session_secret: String,
    /// Cookie `Secure`: true en produccion (HTTPS), false solo en desarrollo local por HTTP.
    pub cookie_secure: bool,
    /// Cabecera con la IP real del cliente (detras de Cloudflare: `cf-connecting-ip`).
    /// `None` (variable vacia) usa solo la IP del par TCP, lo correcto en local.
    pub client_ip_header: Option<String>,
    pub public_base_url: String,
    pub port: u16,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("falta la variable de entorno {0}")]
    Missing(&'static str),
    #[error("SESSION_SECRET debe tener al menos 64 caracteres (por ejemplo 64 bytes aleatorios en hex)")]
    WeakSessionSecret,
}

fn required(name: &'static str) -> Result<String, ConfigError> {
    env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or(ConfigError::Missing(name))
}

/// Interpreta "true/1/yes/on" (sin distinguir mayusculas); cualquier otro valor es falso.
pub fn parse_bool(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

/// Cabecera de IP: ausente usa el valor por defecto; vacia la desactiva.
pub fn parse_ip_header(value: Option<&str>) -> Option<String> {
    match value {
        None => Some("cf-connecting-ip".to_string()),
        Some(v) if v.trim().is_empty() => None,
        Some(v) => Some(v.trim().to_ascii_lowercase()),
    }
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let session_secret = required("SESSION_SECRET")?;
        if session_secret.len() < 64 {
            return Err(ConfigError::WeakSessionSecret);
        }
        let port = env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            supabase_url: env::var("SUPABASE_URL").unwrap_or_default(),
            supabase_service_role_key: env::var("SUPABASE_SERVICE_ROLE_KEY").unwrap_or_default(),
            supabase_bucket: env::var("SUPABASE_BUCKET").unwrap_or_else(|_| "syscore-media".into()),
            session_secret,
            // Seguro por defecto: solo se apaga si se pide de forma explicita.
            cookie_secure: env::var("COOKIE_SECURE").map(|v| parse_bool(&v)).unwrap_or(true),
            client_ip_header: parse_ip_header(env::var("CLIENT_IP_HEADER").ok().as_deref()),
            public_base_url: env::var("PUBLIC_BASE_URL")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .map(|v| v.trim_end_matches('/').to_string())
                .unwrap_or_else(|| format!("http://localhost:{port}")),
            port,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bool_parsing() {
        assert!(parse_bool("true") && parse_bool(" TRUE ") && parse_bool("1"));
        assert!(!parse_bool("false") && !parse_bool("") && !parse_bool("si"));
    }

    #[test]
    fn ip_header_defaults_and_disable() {
        assert_eq!(parse_ip_header(None).as_deref(), Some("cf-connecting-ip"));
        assert_eq!(parse_ip_header(Some("")), None);
        assert_eq!(parse_ip_header(Some(" X-Real-IP ")).as_deref(), Some("x-real-ip"));
    }
}
