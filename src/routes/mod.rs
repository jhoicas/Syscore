//! Composicion del router. Cada submodulo expone su `router()`.
use crate::auth::Backend;
use crate::handlers::public::not_found;
use crate::middleware::{harden, post_limiter, Limiter};
use crate::state::AppState;
use axum::Router;
use axum_login::AuthManagerLayer;
use std::time::Duration;
use tower_http::services::ServeDir;
use tower_sessions::service::SignedCookie;
use tower_sessions_sqlx_store::PostgresStore;

pub mod admin;
pub mod leads;
pub mod public;
pub mod seo;

pub type AuthLayer = AuthManagerLayer<Backend, PostgresStore, SignedCookie>;

/// Limites por IP: login (5 de rafaga, un intento nuevo cada 12 s) y leads
/// (5 de rafaga, uno nuevo cada 30 s).
pub struct Limiters {
    pub login: Limiter,
    pub leads: Limiter,
}

impl Limiters {
    pub fn new(ip_header: Option<&str>) -> Self {
        Self {
            login: post_limiter(ip_header, Duration::from_secs(12), 5),
            leads: post_limiter(ip_header, Duration::from_secs(30), 5),
        }
    }
}

pub fn router(state: AppState, auth: AuthLayer, limiters: &Limiters) -> Router {
    let hsts = state.config.cookie_secure;
    let app = Router::new()
        .merge(public::router())
        .merge(seo::router())
        .nest("/admin", admin::router(&limiters.login))
        .nest("/api/leads", leads::router(&limiters.leads))
        .nest_service("/static", ServeDir::new("static"))
        .fallback(not_found)
        // La sesion envuelve todas las rutas; los guardas por ruta deciden el acceso.
        .layer(auth)
        .with_state(state);
    harden(app, hsts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::models::{Service, SiteSettings};
    use crate::services::cache::{CacheHandle, SiteCache};
    use axum::{
        body::Body,
        extract::ConnectInfo,
        http::{header, Method, Request, StatusCode},
    };
    use sqlx::postgres::PgPoolOptions;
    use std::{net::SocketAddr, sync::Arc};
    use tower::ServiceExt;
    use tower_sessions::{MemoryStore, SessionManagerLayer};
    use uuid::Uuid;

    fn config() -> Config {
        Config {
            database_url: String::new(),
            supabase_url: String::new(),
            supabase_service_role_key: String::new(),
            supabase_bucket: "b".into(),
            session_secret: "s".repeat(64),
            cookie_secure: true,
            client_ip_header: Some("cf-connecting-ip".into()),
            public_base_url: "https://ejemplo.test".into(),
            port: 0,
        }
    }

    /// Router real con pool perezoso (nunca se conecta) y sesiones en memoria:
    /// sirve para probar rutas, guardas, cabeceras y limites sin base de datos.
    async fn app() -> Router {
        let cfg = Arc::new(config());
        let pool = PgPoolOptions::new().connect_lazy("postgres://u:p@127.0.0.1:1/db").unwrap();
        let cache = CacheHandle::new();
        cache
            .replace(SiteCache {
                settings: Some(SiteSettings {
                    id: 1,
                    company_name: "SYSCORE S.A.S.".into(),
                    whatsapp_number: "573184705573".into(),
                    whatsapp_default_message: "Hola".into(),
                    address: String::new(),
                    email: "c@syscore.co".into(),
                    city: "Cali".into(),
                    social_links: serde_json::json!({}),
                    hero_title: "Titulo de prueba".into(),
                    hero_subtitle: "Sub".into(),
                    data_policy_text: "Politica".into(),
                    updated_at: time::OffsetDateTime::UNIX_EPOCH,
                }),
                services: vec![Service {
                    id: Uuid::new_v4(),
                    title: "Software".into(),
                    slug: "desarrollo-de-software".into(),
                    summary: "Resumen".into(),
                    body: "Cuerpo".into(),
                    icon: None,
                    image_url: None,
                    is_featured: true,
                    sort_order: 1,
                    is_active: true,
                    seo_title: None,
                    seo_description: None,
                    updated_at: time::OffsetDateTime::UNIX_EPOCH,
                }],
                sections: vec![],
            })
            .await;
        let state = AppState { pool: pool.clone(), cache, config: cfg.clone() };
        // Misma capa de auth que produccion, con almacen en memoria en lugar de Postgres.
        let session = SessionManagerLayer::new(MemoryStore::default());
        let auth = axum_login::AuthManagerLayerBuilder::new(Backend::new(pool), session).build();
        let limiters = Limiters::new(cfg.client_ip_header.as_deref());
        let hsts = cfg.cookie_secure;
        let router = Router::new()
            .merge(public::router())
            .merge(seo::router())
            .nest("/admin", admin::router(&limiters.login))
            .nest("/api/leads", leads::router(&limiters.leads))
            .fallback(not_found)
            .layer(auth)
            .with_state(state);
        harden(router, hsts)
    }

    fn get(uri: &str) -> Request<Body> {
        let mut req = Request::builder().uri(uri).body(Body::empty()).unwrap();
        req.extensions_mut().insert(ConnectInfo("10.0.0.9:5555".parse::<SocketAddr>().unwrap()));
        req
    }

    fn post_lead(ip: &str, body: &'static str) -> Request<Body> {
        let mut req = Request::builder()
            .method(Method::POST)
            .uri("/api/leads")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header("cf-connecting-ip", ip)
            .body(Body::from(body))
            .unwrap();
        req.extensions_mut().insert(ConnectInfo("10.0.0.9:5555".parse::<SocketAddr>().unwrap()));
        req
    }

    #[tokio::test]
    async fn public_pages_come_from_the_cache() {
        let app = app().await;
        let home = app.clone().oneshot(get("/")).await.unwrap();
        assert_eq!(home.status(), StatusCode::OK);
        let html = String::from_utf8(axum::body::to_bytes(home.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
        assert!(html.contains("Titulo de prueba"));

        let svc = app.clone().oneshot(get("/servicios/desarrollo-de-software")).await.unwrap();
        assert_eq!(svc.status(), StatusCode::OK);
        let missing = app.clone().oneshot(get("/servicios/no-existe")).await.unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let unknown = app.oneshot(get("/ruta-inexistente")).await.unwrap();
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn sitemap_and_robots_are_served() {
        let app = app().await;
        let sitemap = app.clone().oneshot(get("/sitemap.xml")).await.unwrap();
        let xml = String::from_utf8(axum::body::to_bytes(sitemap.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
        assert!(xml.contains("https://ejemplo.test/servicios/desarrollo-de-software"));
        let robots = app.oneshot(get("/robots.txt")).await.unwrap();
        assert_eq!(robots.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn security_headers_are_present() {
        let res = app().await.oneshot(get("/healthz")).await.unwrap();
        let h = res.headers();
        assert_eq!(h["x-content-type-options"], "nosniff");
        assert_eq!(h["x-frame-options"], "DENY");
        assert!(h["content-security-policy"].to_str().unwrap().contains("frame-ancestors 'none'"));
        assert!(h.contains_key("strict-transport-security"));
        assert!(h.contains_key("referrer-policy"));
    }

    #[tokio::test]
    async fn admin_routes_redirect_to_login_without_session() {
        let app = app().await;
        for path in ["/admin", "/admin/leads", "/admin/users"] {
            let res = app.clone().oneshot(get(path)).await.unwrap();
            assert!(res.status().is_redirection(), "{path} debe redirigir, dio {}", res.status());
            let location = res.headers()[header::LOCATION].to_str().unwrap().to_string();
            assert!(location.starts_with("/admin/login"), "{path} -> {location}");
        }
        let logout = Request::builder().method(Method::POST).uri("/admin/logout").body(Body::empty()).unwrap();
        let mut logout = logout;
        logout.extensions_mut().insert(ConnectInfo("10.0.0.9:5555".parse::<SocketAddr>().unwrap()));
        assert!(app.oneshot(logout).await.unwrap().status().is_redirection());
    }

    #[tokio::test]
    async fn lead_without_consent_is_rejected_before_touching_the_database() {
        let res = app()
            .await
            .oneshot(post_lead("203.0.113.1", "name=Ana&email=ana%40empresa.co"))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
        assert!(body.contains("autorizar"));
    }

    #[tokio::test]
    async fn lead_endpoint_is_rate_limited_per_real_ip() {
        let app = app().await;
        let body = "name=Ana&email=ana%40empresa.co";
        for _ in 0..5 {
            let res = app.clone().oneshot(post_lead("203.0.113.50", body)).await.unwrap();
            assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        }
        let blocked = app.clone().oneshot(post_lead("203.0.113.50", body)).await.unwrap();
        assert_eq!(blocked.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(blocked.headers().contains_key(header::RETRY_AFTER));
        // Otra IP real (misma conexion TCP, como detras de Cloudflare) no se ve afectada.
        let other = app.oneshot(post_lead("203.0.113.51", body)).await.unwrap();
        assert_eq!(other.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
