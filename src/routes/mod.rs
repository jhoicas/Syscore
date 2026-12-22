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
        app_parts(storage).await.0
    }

    /// Router y el mango de la cache que lo alimenta (para cambiar contenido a mitad de una prueba).
    async fn app_parts(storage: SharedStorage) -> (Router, CacheHandle) {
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
                slides: vec![],
            })
            .await;
        let state = AppState { pool: pool.clone(), cache: cache.clone(), config: cfg.clone(), storage };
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
        (harden(router, hsts), cache)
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
        let html = body_text(home).await;
        assert!(html.contains("Titulo de prueba"));

        let svc = app.clone().oneshot(get("/desarrollo-de-software")).await.unwrap();
        assert_eq!(svc.status(), StatusCode::OK);
        let missing = app.clone().oneshot(get("/no-existe")).await.unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let unknown = app.oneshot(get("/ruta/inexistente")).await.unwrap();
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    }

    const SLUGS: [(&str, &str); 6] = [
        ("desarrollo-de-software", "Desarrollo de software a medida"),
        ("soporte-ti-mesa-de-ayuda", "Soporte TI y mesa de ayuda"),
        ("infraestructura-ti-redes", "Infraestructura TI y redes"),
        ("seguridad-electronica-cctv", "Seguridad electronica y CCTV"),
        ("equipos-empresariales", "Venta y alquiler de equipos"),
        ("licenciamiento-microsoft-365", "Licenciamiento Microsoft 365"),
    ];

    /// Cache con los seis servicios canonicos, cada uno con SEO propio.
    async fn load_six_services(cache: &CacheHandle, number: &str) {
        let mut snap = cache.snapshot().await;
        snap.settings.as_mut().unwrap().whatsapp_number = number.into();
        snap.services = SLUGS
            .iter()
            .enumerate()
            .map(|(i, (slug, title))| Service {
                id: Uuid::new_v4(),
                title: (*title).into(),
                slug: (*slug).into(),
                summary: format!("Resumen {i}"),
                body: "Cuerpo".into(),
                icon: None,
                image_url: None,
                is_featured: i == 0,
                sort_order: i as i32,
                is_active: true,
                seo_title: Some(format!("SEO title {slug}")),
                seo_description: Some(format!("SEO description {slug}")),
                updated_at: time::OffsetDateTime::UNIX_EPOCH,
            })
            .collect();
        cache.replace(snap).await;
    }

    #[tokio::test]
    async fn every_canonical_service_url_has_its_own_metadata() {
        let (app, cache) = app_parts(Arc::new(MemoryStorage::new())).await;
        load_six_services(&cache, "573184705573").await;
        let mut titles = std::collections::HashSet::new();
        for (slug, _) in SLUGS {
            let res = app.clone().oneshot(get(&format!("/{slug}"))).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK, "/{slug}");
            let html = body_text(res).await;
            assert!(html.contains(&format!("<title>SEO title {slug}</title>")), "{slug}");
            assert!(html.contains(&format!(r#"<meta name="description" content="SEO description {slug}">"#)));
            assert!(html.contains(&format!(r#"<link rel="canonical" href="https://ejemplo.test/{slug}">"#)));
            assert!(html.contains(&format!(r#"<meta property="og:url" content="https://ejemplo.test/{slug}">"#)));
            assert!(html.contains(r#"<meta property="og:title""#) && html.contains(r#"<meta property="og:description""#));
            assert!(html.contains(r#""@type":"Service""#) && html.contains(&format!(r#""url":"https://ejemplo.test/{slug}""#)));
            assert!(titles.insert(slug), "titulo repetido");
        }
    }

    #[tokio::test]
    async fn legacy_service_urls_redirect_permanently_to_the_canonical_one() {
        let app = app().await;
        let res = app.clone().oneshot(get("/servicios/desarrollo-de-software")).await.unwrap();
        assert_eq!(res.status(), StatusCode::PERMANENT_REDIRECT);
        assert_eq!(res.headers()[header::LOCATION], "/desarrollo-de-software");
        let missing = app.oneshot(get("/servicios/no-existe")).await.unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn fixed_routes_win_over_the_service_wildcard() {
        let app = app().await;
        for (path, content_type) in [
            ("/sitemap.xml", "application/xml"),
            ("/robots.txt", "text/plain"),
            ("/llms.txt", "text/markdown"),
            ("/healthz", "text/plain"),
            ("/politica-de-datos", "text/html"),
        ] {
            let res = app.clone().oneshot(get(path)).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK, "{path}");
            assert!(res.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with(content_type), "{path}");
        }
    }

    #[tokio::test]
    async fn sitemap_robots_and_llms_are_served_from_the_cache() {
        let (app, cache) = app_parts(Arc::new(MemoryStorage::new())).await;
        load_six_services(&cache, "573184705573").await;
        let xml = body_text(app.clone().oneshot(get("/sitemap.xml")).await.unwrap()).await;
        assert!(xml.contains("<loc>https://ejemplo.test/</loc>"));
        for (slug, _) in SLUGS {
            assert!(xml.contains(&format!("<loc>https://ejemplo.test/{slug}</loc>")), "{slug}");
        }
        assert!(!xml.contains("/servicios/") && !xml.contains("/admin"));

        let robots = body_text(app.clone().oneshot(get("/robots.txt")).await.unwrap()).await;
        for bot in ["GPTBot", "ClaudeBot", "PerplexityBot"] {
            assert!(robots.contains(&format!("User-agent: {bot}\nAllow: /")), "{bot}");
        }
        assert!(robots.contains("Sitemap: https://ejemplo.test/sitemap.xml"));

        let llms = body_text(app.oneshot(get("/llms.txt")).await.unwrap()).await;
        assert!(llms.starts_with("# SYSCORE S.A.S."));
        for (slug, title) in SLUGS {
            assert!(llms.contains(&format!("[{title}](https://ejemplo.test/{slug})")), "{slug}");
        }
        assert!(llms.contains("Cali, Yumbo, Palmira, Jamundí") && llms.contains("Valle del Cauca, Colombia"));
    }

    #[tokio::test]
    async fn whatsapp_number_changes_reach_every_public_surface() {
        let (app, cache) = app_parts(Arc::new(MemoryStorage::new())).await;
        load_six_services(&cache, "573184705573").await;
        let surfaces = ["/", "/desarrollo-de-software", "/llms.txt", "/politica-de-datos"];
        for path in surfaces {
            let body = body_text(app.clone().oneshot(get(path)).await.unwrap()).await;
            assert!(body.contains("https://wa.me/573184705573"), "{path} (boton flotante y CTAs)");
        }
        let home = body_text(app.clone().oneshot(get("/")).await.unwrap()).await;
        assert!(home.contains(r#""telephone":"+573184705573""#));

        // Un cambio en la cache (lo que hace refresh_cache al guardar Ajustes) se ve de inmediato.
        load_six_services(&cache, "573001112233").await;
        for path in surfaces {
            let body = body_text(app.clone().oneshot(get(path)).await.unwrap()).await;
            assert!(body.contains("https://wa.me/573001112233"), "{path}");
            assert!(!body.contains("573184705573"), "{path} conserva el numero anterior");
        }
        let service = body_text(app.clone().oneshot(get("/desarrollo-de-software")).await.unwrap()).await;
        assert!(service.contains(r#""telephone":"+573001112233""#));
        assert!(service.contains(r#"class="fab" href="https://wa.me/573001112233"#), "boton flotante contextual");
    }

    #[tokio::test]
    async fn lead_form_is_on_home_and_service_pages_with_unchecked_consent() {
        let app = app().await;
        for path in ["/", "/desarrollo-de-software"] {
            let html = body_text(app.clone().oneshot(get(path)).await.unwrap()).await;
            assert!(html.contains(r#"hx-post="/api/leads""#), "{path}");
            assert!(html.contains(r#"name="data_consent""#) && html.contains("required"), "{path}");
            assert!(!html.contains("checked"), "{path}: la casilla no puede ir premarcada");
            assert!(html.contains(r#"href="/politica-de-datos""#), "{path}");
        }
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
        for uri in ["/admin/settings", "/admin/services", "/admin/sections", "/admin/carousel", "/admin/media", "/admin/leads"] {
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
        let gets = ["/admin/settings", "/admin/services", "/admin/services/new", "/admin/sections", "/admin/sections/new", "/admin/carousel", "/admin/carousel/new", "/admin/media"];
        for uri in gets {
            let res = app.clone().oneshot(get(uri)).await.unwrap();
            assert!(res.status().is_redirection(), "GET {uri} sin sesion debe redirigir");
        }
        let posts = [
            "/admin/settings".to_string(),
            "/admin/services".to_string(),
            format!("/admin/services/{id}/active"),
            "/admin/sections".to_string(),
            "/admin/carousel".to_string(),
            format!("/admin/carousel/{id}"),
            format!("/admin/carousel/{id}/active"),
            format!("/admin/carousel/{id}/order"),
            format!("/admin/carousel/{id}/move"),
            format!("/admin/carousel/{id}/delete"),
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

    /// Busca JS en linea en las plantillas bajo `path` (archivo o carpeta): un `<script>` sin `src` o manejadores `onclick=`
    /// que la CSP bloquearia. Un bloque de datos `application/ld+json` no se ejecuta y se permite si `allow_ld_json`.
    fn inline_js_offenders(path: &std::path::Path, allow_ld_json: bool, found: &mut Vec<String>) {
        if path.is_dir() {
            for entry in std::fs::read_dir(path).unwrap() {
                inline_js_offenders(&entry.unwrap().path(), allow_ld_json, found);
            }
        } else if path.extension().is_some_and(|e| e == "html") {
            let text = std::fs::read_to_string(path).unwrap();
            for (n, line) in text.lines().enumerate() {
                let inline_script = line.match_indices("<script").any(|(i, _)| {
                    let tag = line[i..].split('>').next().unwrap_or("");
                    !tag.contains("src=") && !(allow_ld_json && tag.contains(r#"type="application/ld+json""#))
                });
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

    /// Ninguna plantilla del panel puede traer scripts en linea ni manejadores `onclick=`: la CSP los bloquearia.
    #[test]
    fn admin_templates_have_no_inline_scripts_or_event_handlers() {
        let mut found = Vec::new();
        inline_js_offenders(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/admin"), false, &mut found);
        assert!(found.is_empty(), "JS en linea en: {found:?}");
    }

    /// Lo mismo para todo lo publico: base, paginas y componentes. Solo se admite el JSON-LD (datos, no codigo).
    #[test]
    fn public_templates_have_no_inline_scripts_or_event_handlers() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let mut found = Vec::new();
        for part in ["base.html", "public", "components"] {
            inline_js_offenders(&root.join(part), true, &mut found);
        }
        assert!(found.is_empty(), "JS en linea en: {found:?}");
    }

    /// Los estilos del sitio publico viven en un archivo propio: sin `<style>` ni atributos `style=` en las plantillas.
    #[test]
    fn public_templates_have_no_inline_styles() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let mut found = Vec::new();
        for part in ["base.html", "public", "components"] {
            let mut stack = vec![root.join(part)];
            while let Some(path) = stack.pop() {
                if path.is_dir() {
                    stack.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
                } else if path.extension().is_some_and(|e| e == "html") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    if text.contains("<style") || text.contains(" style=") {
                        found.push(path.display().to_string());
                    }
                }
            }
        }
        assert!(found.is_empty(), "estilos en linea en: {found:?}");
    }

    /// El panel tampoco lleva estilos en linea: todo sale de app.css (compilado de input.css).
    #[test]
    fn admin_templates_have_no_inline_styles() {
        let mut stack = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/admin")];
        let mut found = Vec::new();
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                stack.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            } else if path.extension().is_some_and(|e| e == "html") {
                let text = std::fs::read_to_string(&path).unwrap();
                if text.contains("<style") || text.contains(" style=") {
                    found.push(path.display().to_string());
                }
            }
        }
        assert!(found.is_empty(), "estilos en linea en: {found:?}");
    }

    /// Spotlight del hero y del ingreso: canvas desde JS externo, solo con puntero fino y sin reduced-motion,
    /// sin capturar el puntero y sin depender de mask-image.
    #[test]
    fn spotlight_is_external_gated_and_cross_browser() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |f: &str| std::fs::read_to_string(root.join(f)).unwrap();
        for js in ["static/js/home.js", "static/js/admin.js"] {
            let code = read(js);
            assert!(code.contains("function spotlight(") && code.contains("createElement('canvas')") && code.contains("getContext('2d')"), "{js} debe pintar con canvas");
            assert!(code.contains("(hover: hover) and (pointer: fine)") && code.contains("if (reduce ||"), "{js} debe limitarse a puntero fino sin reduced-motion");
            assert!(code.contains("requestAnimationFrame") && code.contains("pointerleave"), "{js} debe animar por cuadro y desvanecerse al salir");
        }
        for css in ["static/css/site.css", "static/css/input.css"] {
            let text = read(css);
            let spot = text.split(".spot {").nth(1).unwrap_or_else(|| panic!("{css} sin .spot")).split('}').next().unwrap();
            assert!(spot.contains("pointer-events:none") || spot.contains("pointer-events: none"), "{css}: .spot no debe capturar el puntero");
            assert!(text.contains("(hover: none), (pointer: coarse), (prefers-reduced-motion: reduce)"), "{css}: sin spotlight en tactil ni con reduced-motion");
            assert!(!text.contains("mask-image"), "{css}: sin mask-image");
        }
        assert!(read("templates/admin/login.html").contains("data-spotlight"));
        assert!(read("templates/public/home.html").contains(r#"id="hero""#));
    }

    /// Todo lo que las paginas publicas referencian existe y viene de 'self' (CSP: sin CDN ni fuentes externas).
    #[test]
    fn public_assets_exist_and_come_from_self() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for file in [
            "static/css/site.css",
            "static/js/home.js",
            "static/js/htmx.min.js",
            "static/engine/scrollcraft.css",
            "static/engine/scrollcraft.js",
            "static/fonts/barlow-condensed-latin-600-normal.woff2",
            "static/fonts/ibm-plex-sans-latin-400-normal.woff2",
        ] {
            assert!(root.join(file).is_file(), "falta {file}");
        }
        let css = std::fs::read_to_string(root.join("static/css/site.css")).unwrap();
        assert!(!css.contains("http://") && !css.contains("https://"), "site.css no debe cargar recursos externos");
        for url in css.split("url(\"").skip(1) {
            let path = url.split('"').next().unwrap();
            assert!(root.join(path.trim_start_matches('/')).is_file(), "@font-face apunta a {path}");
        }
    }
    fn test_slide(title: &str, active: bool) -> crate::models::CarouselSlide {
        crate::models::CarouselSlide {
            id: Uuid::new_v4(),
            eyebrow: "Software".into(),
            title: title.into(),
            body: "Descripcion corta".into(),
            image_url: None,
            alt_text: String::new(),
            cta_label: None,
            cta_url: None,
            sort_order: 1,
            is_active: active,
            updated_at: time::OffsetDateTime::UNIX_EPOCH,
        }
    }

    /// La portada refleja la cache al instante: con diapositivas activas muestra el carrusel; sin ellas, lo oculta.
    #[tokio::test]
    async fn home_carousel_follows_the_cache_and_hides_when_empty() {
        let (app, cache) = app_parts(Arc::new(MemoryStorage::new())).await;
        let html = body_text(app.clone().oneshot(get("/")).await.unwrap()).await;
        assert!(!html.contains("data-carousel-track"), "sin diapositivas no hay carrusel");

        let mut snap = cache.snapshot().await;
        // `refresh_cache` solo carga activas: aqui se simula el mismo contrato.
        snap.slides = [test_slide("Pilar visible", true), test_slide("Pilar oculto", false)].into_iter().filter(|s| s.is_active).collect();
        cache.replace(snap).await;
        let html = body_text(app.clone().oneshot(get("/")).await.unwrap()).await;
        assert!(html.contains("data-carousel-track") && html.contains("Pilar visible"));
        assert!(!html.contains("Pilar oculto"), "las inactivas no salen");

        let mut snap = cache.snapshot().await;
        snap.slides.clear();
        cache.replace(snap).await;
        let html = body_text(app.oneshot(get("/")).await.unwrap()).await;
        assert!(!html.contains("data-carousel-track") && !html.contains("Pilar visible"));
    }

    /// El carrusel usa scroll-snap nativo, controles con area tactil de 44px y JS externo con teclado.
    #[test]
    fn carousel_assets_use_native_snap_and_touch_targets() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let css = std::fs::read_to_string(root.join("static/css/site.css")).unwrap();
        assert!(css.contains("scroll-snap-type: x mandatory") && css.contains("scroll-snap-align:start"));
        for rule in [".rail__btn {", ".rail__dot {"] {
            let block = css.split(rule).nth(1).unwrap_or_else(|| panic!("falta {rule}")).split('}').next().unwrap();
            assert!(block.contains("width: 2.75rem") && block.contains("height: 2.75rem"), "{rule} debe medir 44px: {block}");
        }
        assert!(css.contains(".slide__cta") && css.contains("min-height: 2.75rem"));
        assert!(!css.contains("box-shadow") && !css.contains("text-shadow"), "sin sombras ni brillos");
        let js = std::fs::read_to_string(root.join("static/js/home.js")).unwrap();
        for needle in ["data-carousel-prev", "data-carousel-next", "data-carousel-dot", "ArrowLeft", "ArrowRight"] {
            assert!(js.contains(needle), "home.js debe manejar {needle}");
        }
        assert!(!js.contains("eval(") && !js.contains("new Function"));
    }

    /// Las micro-interacciones viven en JS externo y respetan prefers-reduced-motion en CSS y JS.
    #[test]
    fn micro_interactions_are_external_and_respect_reduced_motion() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |f: &str| std::fs::read_to_string(root.join(f)).unwrap();
        let (home, admin) = (read("static/js/home.js"), read("static/js/admin.js"));
        for needle in ["data-magnet", "data-menu-toggle", "data-progress", "rail__ink", "is-loading", "prefers-reduced-motion"] {
            assert!(home.contains(needle), "home.js debe manejar {needle}");
        }
        for needle in ["data-hold-confirm", "hold-confirmed", "data-switch", "htmx:xhr:progress", "prefers-reduced-motion"] {
            assert!(admin.contains(needle), "admin.js debe manejar {needle}");
        }
        let site = read("static/css/site.css");
        let reduced = site.rsplit("@media (prefers-reduced-motion: reduce)").next().unwrap();
        for sel in [".btn[data-magnet]", ".rail__ink", ".menu", ".ph--img", ".btn[data-progress]"] {
            assert!(reduced.contains(sel), "site.css debe apagar el movimiento de {sel}");
        }
        let input = read("static/css/input.css");
        assert!(input.contains("prefers-reduced-motion") && input.contains(".adm-switch") && input.contains(".adm-hold"));
        assert!(!site.contains("box-shadow") && !input.contains("box-shadow"), "sin sombras ni brillos");
        // El motor de scroll-craft no se toca: las micro-interacciones no lo referencian como destino de cambios.
        assert!(!read("static/engine/scrollcraft.css").contains("data-magnet"));
    }
}
