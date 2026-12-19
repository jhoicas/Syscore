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
    use crate::auth::password;
    use crate::config::Config;
    use crate::models::{Service, SiteSettings};
    use crate::repositories::admin_users::AdminUserRow;
    use crate::services::cache::{CacheHandle, SiteCache};
    use crate::services::storage::{MemoryStorage, SharedStorage, SupabaseStorage};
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

    const TEST_PASSWORD: &str = "contrasena-de-prueba-123";
    const OWNER_EMAIL: &str = "owner@syscore.test";
    const EDITOR_EMAIL: &str = "editor@syscore.test";

    fn test_users() -> Vec<AdminUserRow> {
        // Un solo hash Argon2id para todas las pruebas: calcularlo cuesta.
        static HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let hash = HASH.get_or_init(|| password::hash_password(TEST_PASSWORD).unwrap()).clone();
        let row = |email: &str, role: &str| AdminUserRow {
            id: Uuid::new_v4(),
            email: email.into(),
            password_hash: hash.clone(),
            full_name: "Prueba".into(),
            role: role.into(),
            is_active: true,
            created_at: time::OffsetDateTime::UNIX_EPOCH,
        };
        vec![row(OWNER_EMAIL, "owner"), row(EDITOR_EMAIL, "editor")]
    }

    /// Router real con pool perezoso (nunca se conecta) y sesiones en memoria:
    /// sirve para probar rutas, guardas, cabeceras y limites sin base de datos.
    async fn app() -> Router {
        app_with(Arc::new(MemoryStorage::new())).await
    }

    async fn app_with(storage: SharedStorage) -> Router {
        let cfg = Arc::new(config());
        // La base no existe: las consultas fallan en seguida (500) en vez de esperar 30 s.
        let pool = PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(200))
            .connect_lazy("postgres://u:p@127.0.0.1:1/db")
            .unwrap();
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
        let state = AppState { pool: pool.clone(), cache, config: cfg.clone(), storage };
        // Misma capa de auth que produccion, con almacen en memoria en lugar de Postgres.
        let session = SessionManagerLayer::new(MemoryStore::default());
        let auth = axum_login::AuthManagerLayerBuilder::new(Backend::new(pool).with_test_users(test_users()), session).build();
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

    // -----------------------------------------------------------------------
    // Panel: sesion, permisos y subida de imagenes (sin base de datos real)
    // -----------------------------------------------------------------------

    fn with_peer(mut req: Request<Body>) -> Request<Body> {
        req.extensions_mut().insert(ConnectInfo("10.0.0.9:5555".parse::<SocketAddr>().unwrap()));
        req
    }

    async fn body_text(res: axum::response::Response) -> String {
        String::from_utf8(axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap()
    }

    /// Inicia sesion por `POST /admin/login` y devuelve la cookie para las siguientes peticiones.
    async fn login(app: &Router, email: &str) -> String {
        let body = format!("email={}&password={TEST_PASSWORD}", email.replace('@', "%40"));
        let req = with_peer(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body))
                .unwrap(),
        );
        let res = app.clone().oneshot(req).await.unwrap();
        assert!(res.status().is_redirection(), "el inicio de sesion debe redirigir, dio {}", res.status());
        res.headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .find_map(|v| v.to_str().ok()?.split(';').next().map(str::to_string))
            .expect("cookie de sesion")
    }

    fn authed(method: Method, uri: &str, cookie: &str) -> Request<Body> {
        with_peer(
            Request::builder()
                .method(method)
                .uri(uri)
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("active=true&password=una-contrasena-larga-1"))
                .unwrap(),
        )
    }

    #[tokio::test]
    async fn editor_is_blocked_from_every_administrator_route() {
        let app = app().await;
        let cookie = login(&app, EDITOR_EMAIL).await;
        let id = Uuid::new_v4();
        for (method, uri) in [
            (Method::GET, "/admin/users".to_string()),
            (Method::POST, "/admin/users".to_string()),
            (Method::POST, format!("/admin/users/{id}/active")),
            (Method::POST, format!("/admin/users/{id}/password")),
        ] {
            let res = app.clone().oneshot(authed(method.clone(), &uri, &cookie)).await.unwrap();
            assert_eq!(res.status(), StatusCode::FORBIDDEN, "{method} {uri} debe dar 403 al editor");
        }
    }

    #[tokio::test]
    async fn editor_reaches_content_routes_and_owner_reaches_users() {
        let app = app().await;
        let editor = login(&app, EDITOR_EMAIL).await;
        // Pasan la guarda de permisos; la base no existe, asi que el handler falla despues (500), nunca 403 ni login.
        for uri in ["/admin/settings", "/admin/services", "/admin/sections", "/admin/media", "/admin/leads"] {
            let res = app.clone().oneshot(authed(Method::GET, uri, &editor)).await.unwrap();
            assert_ne!(res.status(), StatusCode::FORBIDDEN, "el editor debe poder entrar a {uri}");
            assert!(!res.status().is_redirection(), "{uri} no debe mandar al login con sesion");
        }
        let owner = login(&app, OWNER_EMAIL).await;
        let res = app.clone().oneshot(authed(Method::GET, "/admin/users", &owner)).await.unwrap();
        assert_ne!(res.status(), StatusCode::FORBIDDEN);
        assert!(!res.status().is_redirection());
    }

    #[tokio::test]
    async fn every_new_admin_route_requires_a_session() {
        let app = app().await;
        let id = Uuid::new_v4();
        let gets = ["/admin/settings", "/admin/services", "/admin/services/new", "/admin/sections", "/admin/sections/new", "/admin/media"];
        for uri in gets {
            let res = app.clone().oneshot(get(uri)).await.unwrap();
            assert!(res.status().is_redirection(), "GET {uri} sin sesion debe redirigir");
        }
        let posts = [
            "/admin/settings".to_string(),
            "/admin/services".to_string(),
            format!("/admin/services/{id}/active"),
            "/admin/sections".to_string(),
            "/admin/media".to_string(),
            format!("/admin/media/{id}/delete"),
            format!("/admin/leads/{id}/status"),
            "/admin/users".to_string(),
        ];
        for uri in posts {
            let req = with_peer(Request::builder().method(Method::POST).uri(&uri).body(Body::empty()).unwrap());
            let res = app.clone().oneshot(req).await.unwrap();
            assert!(res.status().is_redirection(), "POST {uri} sin sesion debe redirigir, dio {}", res.status());
        }
    }

    const BOUNDARY: &str = "----syscoretest";
    const PNG_BYTES: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0, 0, 0, 0, 0];

    /// Cuerpo multipart con un archivo opcional (`content_type`, bytes) y un `alt_text` opcional.
    fn upload_request(cookie: &str, file: Option<(&str, &[u8])>, alt: Option<&str>) -> Request<Body> {
        let mut body: Vec<u8> = Vec::new();
        if let Some((content_type, bytes)) = file {
            body.extend_from_slice(
                format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"foto.png\"\r\nContent-Type: {content_type}\r\n\r\n").as_bytes(),
            );
            body.extend_from_slice(bytes);
            body.extend_from_slice(b"\r\n");
        }
        if let Some(alt) = alt {
            body.extend_from_slice(
                format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"alt_text\"\r\n\r\n{alt}\r\n").as_bytes(),
            );
        }
        body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
        with_peer(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/media")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={BOUNDARY}"))
                .header(header::CONTENT_LENGTH, body.len())
                .body(Body::from(body))
                .unwrap(),
        )
    }

    #[tokio::test]
    async fn upload_rejects_bad_files_before_touching_storage_or_database() {
        let storage = Arc::new(MemoryStorage::new());
        let app = app_with(storage.clone()).await;
        let cookie = login(&app, EDITOR_EMAIL).await;

        // Sin alt_text.
        let res = app.clone().oneshot(upload_request(&cookie, Some(("image/png", PNG_BYTES)), None)).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body_text(res).await.contains("texto alternativo"));

        // alt_text en blanco.
        let res = app.clone().oneshot(upload_request(&cookie, Some(("image/png", PNG_BYTES)), Some("   "))).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Sin archivo.
        let res = app.clone().oneshot(upload_request(&cookie, None, Some("Descripcion"))).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // HTML disfrazado de PNG: el contenido real no es una imagen.
        let res = app
            .clone()
            .oneshot(upload_request(&cookie, Some(("image/png", b"<html><script>alert(1)</script></html>")), Some("x")))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // PNG real declarado como JPEG.
        let res = app.clone().oneshot(upload_request(&cookie, Some(("image/jpeg", PNG_BYTES)), Some("x"))).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // GIF no permitido.
        let res = app.clone().oneshot(upload_request(&cookie, Some(("image/gif", b"GIF89a......")), Some("x"))).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

        assert_eq!(storage.len(), 0, "ninguna subida invalida debe llegar a Storage");
    }

    #[tokio::test]
    async fn upload_over_5_mib_is_rejected_with_413() {
        let storage = Arc::new(MemoryStorage::new());
        let app = app_with(storage.clone()).await;
        let cookie = login(&app, EDITOR_EMAIL).await;

        // Un poco mas de 5 MiB de archivo: cabe en el sobre, lo rechaza la validacion.
        let mut big = PNG_BYTES.to_vec();
        big.resize(crate::services::media::MAX_IMAGE_BYTES + 1, 0);
        let res = app.clone().oneshot(upload_request(&cookie, Some(("image/png", &big)), Some("x"))).await.unwrap();
        assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert!(body_text(res).await.contains("5 MiB"));

        // Mucho mas grande: lo corta el limite del cuerpo por Content-Length.
        let huge = vec![0u8; crate::middleware::UPLOAD_BODY_BYTES + 1024];
        let res = app.clone().oneshot(upload_request(&cookie, Some(("image/png", &huge)), Some("x"))).await.unwrap();
        assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(storage.len(), 0);
    }

    #[tokio::test]
    async fn valid_upload_that_cannot_be_recorded_is_removed_from_storage() {
        let storage = Arc::new(MemoryStorage::new());
        let app = app_with(storage.clone()).await;
        let cookie = login(&app, EDITOR_EMAIL).await;
        // La imagen es valida: se sube. El registro en Postgres falla (no hay base) y el objeto se retira.
        let res = app
            .clone()
            .oneshot(upload_request(&cookie, Some(("image/png", PNG_BYTES)), Some("Rack de servidores")))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(storage.len(), 0, "no deben quedar objetos huerfanos en Storage");
    }

    #[tokio::test]
    async fn upload_reports_clearly_when_storage_is_not_configured() {
        let unconfigured: SharedStorage = Arc::new(SupabaseStorage::from_config(&config()));
        let app = app_with(unconfigured).await;
        let cookie = login(&app, EDITOR_EMAIL).await;
        let res = app
            .clone()
            .oneshot(upload_request(&cookie, Some(("image/png", PNG_BYTES)), Some("Rack")))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
        let text = body_text(res).await;
        assert!(text.contains("no está configurado"));
        assert!(!text.contains("SUPABASE_SERVICE_ROLE_KEY=") && !text.contains("Bearer"), "sin secretos en la respuesta");
    }

    #[tokio::test]
    async fn only_the_upload_route_accepts_large_bodies() {
        let app = app().await;
        let cookie = login(&app, EDITOR_EMAIL).await;
        let big = "a".repeat(crate::middleware::MAX_BODY_BYTES + 10);
        let req = with_peer(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/settings")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::CONTENT_LENGTH, big.len())
                .body(Body::from(big))
                .unwrap(),
        );
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn csp_allows_htmx_without_opening_inline_scripts() {
        let res = app().await.oneshot(get("/healthz")).await.unwrap();
        let csp = res.headers()["content-security-policy"].to_str().unwrap().to_string();
        let script_src = csp.split(';').map(str::trim).find(|d| d.starts_with("script-src")).unwrap();
        assert_eq!(script_src, "script-src 'self'", "htmx y admin.js se sirven desde /static: no hace falta nada mas");
        assert!(!csp.contains("unsafe-eval") && !script_src.contains("unsafe-inline"));
        // Los archivos que la pagina referencia existen.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for file in ["static/js/htmx.min.js", "static/js/admin.js"] {
            assert!(root.join(file).is_file(), "falta {file}");
        }
    }

    /// Ninguna plantilla del panel puede traer scripts en linea ni manejadores `onclick=`: la CSP los bloquearia.
    #[test]
    fn admin_templates_have_no_inline_scripts_or_event_handlers() {
        fn visit(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    visit(&path, found);
                } else if path.extension().is_some_and(|e| e == "html") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for (n, line) in text.lines().enumerate() {
                        let inline_script = line.match_indices("<script").any(|(i, _)| !line[i..].split('>').next().unwrap_or("").contains("src="));
                        let handler = line.split_whitespace().any(|w| {
                            w.len() > 3 && w.starts_with("on") && w[2..].chars().take_while(char::is_ascii_alphabetic).count() >= 3 && w.contains('=')
                                && w.split('=').next().is_some_and(|name| name.chars().all(|c| c.is_ascii_alphabetic()))
                        });
                        if inline_script || handler || line.contains("javascript:") {
                            found.push(format!("{}:{}", path.display(), n + 1));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        visit(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/admin"), &mut found);
        assert!(found.is_empty(), "JS en linea en: {found:?}");
    }
}
