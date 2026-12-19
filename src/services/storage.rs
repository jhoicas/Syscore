//! Cliente de almacenamiento de imagenes detras de un trait.
//!
//! `SupabaseStorage` habla con la API REST de Supabase Storage usando
//! `SUPABASE_URL` y `SUPABASE_SERVICE_ROLE_KEY`, que viven solo en el backend.
//! Las pruebas usan `MemoryStorage` y nunca tocan la red.
use crate::config::Config;
use async_trait::async_trait;
use std::{sync::Arc, time::Duration};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("Supabase Storage no está configurado (faltan SUPABASE_URL o SUPABASE_SERVICE_ROLE_KEY)")]
    NotConfigured,
    #[error("Storage respondio {status}: {body}")]
    Remote { status: u16, body: String },
    #[error("fallo de red con Storage: {0}")]
    Network(String),
}

#[async_trait]
pub trait MediaStorage: Send + Sync {
    /// Sube el objeto en `path` (sin sobrescribir uno existente).
    async fn upload(&self, path: &str, content_type: &str, bytes: Vec<u8>) -> Result<(), StorageError>;
    /// Borra el objeto. Que ya no exista cuenta como exito.
    async fn delete(&self, path: &str) -> Result<(), StorageError>;
    /// URL publica del objeto (el bucket es publico para lectura).
    fn public_url(&self, path: &str) -> String;
}

pub type SharedStorage = Arc<dyn MediaStorage>;

pub struct SupabaseStorage {
    client: reqwest::Client,
    base_url: String,
    service_key: String,
    bucket: String,
}

impl SupabaseStorage {
    pub fn from_config(cfg: &Config) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("cliente HTTP con rustls");
        Self {
            client,
            base_url: cfg.supabase_url.trim().trim_end_matches('/').to_string(),
            service_key: cfg.supabase_service_role_key.trim().to_string(),
            bucket: cfg.supabase_bucket.trim().to_string(),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.base_url.is_empty() && !self.service_key.is_empty() && !self.bucket.is_empty()
    }

    fn object_url(&self, path: &str) -> String {
        format!("{}/storage/v1/object/{}/{}", self.base_url, self.bucket, path)
    }

    async fn remote_error(response: reqwest::Response) -> StorageError {
        let status = response.status().as_u16();
        let body = response.text().await.unwrap_or_default();
        StorageError::Remote { status, body: body.chars().take(300).collect() }
    }
}

#[async_trait]
impl MediaStorage for SupabaseStorage {
    async fn upload(&self, path: &str, content_type: &str, bytes: Vec<u8>) -> Result<(), StorageError> {
        if !self.is_configured() {
            return Err(StorageError::NotConfigured);
        }
        let response = self
            .client
            .post(self.object_url(path))
            .bearer_auth(&self.service_key)
            .header("apikey", &self.service_key)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .header("x-upsert", "false")
            .body(bytes)
            .send()
            .await
            .map_err(|e| StorageError::Network(e.without_url().to_string()))?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err(Self::remote_error(response).await)
        }
    }

    async fn delete(&self, path: &str) -> Result<(), StorageError> {
        if !self.is_configured() {
            return Err(StorageError::NotConfigured);
        }
        let response = self
            .client
            .delete(self.object_url(path))
            .bearer_auth(&self.service_key)
            .header("apikey", &self.service_key)
            .send()
            .await
            .map_err(|e| StorageError::Network(e.without_url().to_string()))?;
        if response.status().is_success() || response.status() == reqwest::StatusCode::NOT_FOUND {
            Ok(())
        } else {
            Err(Self::remote_error(response).await)
        }
    }

    fn public_url(&self, path: &str) -> String {
        format!("{}/storage/v1/object/public/{}/{}", self.base_url, self.bucket, path)
    }
}

/// Almacen en memoria para pruebas unitarias y de integracion.
#[cfg(test)]
pub struct MemoryStorage {
    pub objects: std::sync::Mutex<std::collections::HashMap<String, (String, Vec<u8>)>>,
    /// Si es true, `delete` falla (para probar que no se borra el registro en ese caso).
    pub fail_delete: std::sync::atomic::AtomicBool,
}

#[cfg(test)]
impl MemoryStorage {
    pub fn new() -> Self {
        Self { objects: Default::default(), fail_delete: Default::default() }
    }

    pub fn len(&self) -> usize {
        self.objects.lock().unwrap().len()
    }
}

#[cfg(test)]
#[async_trait]
impl MediaStorage for MemoryStorage {
    async fn upload(&self, path: &str, content_type: &str, bytes: Vec<u8>) -> Result<(), StorageError> {
        let mut objects = self.objects.lock().unwrap();
        if objects.contains_key(path) {
            return Err(StorageError::Remote { status: 409, body: "Duplicate".into() });
        }
        objects.insert(path.to_string(), (content_type.to_string(), bytes));
        Ok(())
    }

    async fn delete(&self, path: &str) -> Result<(), StorageError> {
        if self.fail_delete.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(StorageError::Network("caida simulada".into()));
        }
        self.objects.lock().unwrap().remove(path);
        Ok(())
    }

    fn public_url(&self, path: &str) -> String {
        format!("https://storage.test/public/{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(url: &str, key: &str) -> Config {
        Config {
            database_url: String::new(),
            supabase_url: url.into(),
            supabase_service_role_key: key.into(),
            supabase_bucket: "syscore-media".into(),
            session_secret: "s".repeat(64),
            cookie_secure: true,
            client_ip_header: None,
            public_base_url: String::new(),
            port: 0,
        }
    }

    #[test]
    fn builds_object_and_public_urls() {
        let s = SupabaseStorage::from_config(&cfg("https://abc.supabase.co/", "k"));
        assert_eq!(
            s.object_url("uploads/2026/a.png"),
            "https://abc.supabase.co/storage/v1/object/syscore-media/uploads/2026/a.png"
        );
        assert_eq!(
            s.public_url("uploads/2026/a.png"),
            "https://abc.supabase.co/storage/v1/object/public/syscore-media/uploads/2026/a.png"
        );
    }

    #[tokio::test]
    async fn unconfigured_storage_fails_without_touching_the_network() {
        let s = SupabaseStorage::from_config(&cfg("", ""));
        assert!(!s.is_configured());
        assert!(matches!(s.upload("a.png", "image/png", vec![1]).await, Err(StorageError::NotConfigured)));
        assert!(matches!(s.delete("a.png").await, Err(StorageError::NotConfigured)));
    }

    #[tokio::test]
    async fn memory_storage_round_trip() {
        let m = MemoryStorage::new();
        m.upload("a.png", "image/png", vec![1, 2]).await.unwrap();
        assert_eq!(m.len(), 1);
        assert!(m.upload("a.png", "image/png", vec![3]).await.is_err(), "no sobrescribe");
        m.delete("a.png").await.unwrap();
        assert_eq!(m.len(), 0);
        m.delete("a.png").await.unwrap();
    }
}
