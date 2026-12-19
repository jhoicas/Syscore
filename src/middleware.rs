//! Endurecimiento HTTP: rate limiting (tower-governor), compresion, limite de
//! cuerpo, trazas y cabeceras de seguridad (tower-http).
use axum::{
    body::Body,
    http::{header, HeaderName, HeaderValue, Method, Request, Response, StatusCode},
    Router,
};
use std::{
    net::IpAddr,
    sync::Arc,
    time::Duration,
};
use tower_governor::{
    governor::{GovernorConfig, GovernorConfigBuilder},
    key_extractor::{KeyExtractor, PeerIpKeyExtractor},
    GovernorError, GovernorLayer,
};
use governor::middleware::NoOpMiddleware;
use tower_http::{
    compression::CompressionLayer,
    limit::RequestBodyLimitLayer,
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

/// Tope global del cuerpo de una peticion (los formularios son pequenos).
/// Las subidas de media del panel (Prompt 4) usaran su propio limite mayor.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

// ---------------------------------------------------------------------------
// Extractor de IP real
// ---------------------------------------------------------------------------

/// Obtiene la IP del cliente desde `CLIENT_IP_HEADER` (por ejemplo
/// `cf-connecting-ip` detras de Cloudflare/Caddy). Si la cabecera no esta
/// configurada, falta o no contiene una IP valida, recurre a la IP del par TCP
/// (`PeerIpKeyExtractor`), que es lo correcto en local.
///
/// Solo configure la cabecera cuando TODO el trafico pase por el proxy que la
/// escribe: de lo contrario cualquiera podria falsearla y esquivar el limite.
#[derive(Clone, Debug)]
pub struct ClientIpExtractor {
    header: Option<HeaderName>,
}

impl ClientIpExtractor {
    pub fn new(header: Option<&str>) -> Self {
        let header = header.and_then(|h| HeaderName::from_bytes(h.trim().as_bytes()).ok());
        Self { header }
    }
}

/// Primera IP valida de un valor de cabecera (admite listas `ip1, ip2`).
pub fn ip_from_header_value(value: &str) -> Option<IpAddr> {
    value.split(',').next()?.trim().parse().ok()
}

impl KeyExtractor for ClientIpExtractor {
    type Key = IpAddr;

    fn extract<T>(&self, req: &Request<T>) -> Result<Self::Key, GovernorError> {
        if let Some(name) = &self.header {
            if let Some(ip) = req
                .headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .and_then(ip_from_header_value)
            {
                return Ok(ip);
            }
        }
        PeerIpKeyExtractor.extract(req)
    }
}

pub type Limiter = Arc<GovernorConfig<ClientIpExtractor, NoOpMiddleware>>;

/// Limitador solo para `POST`: una recarga de la pagina de login no consume cupo.
/// Rellena un permiso cada `replenish` y admite una rafaga de `burst`.
pub fn post_limiter(header: Option<&str>, replenish: Duration, burst: u32) -> Limiter {
    let mut builder = GovernorConfigBuilder::default().key_extractor(ClientIpExtractor::new(header));
    let config = builder
        .period(replenish)
        .burst_size(burst)
        .methods(vec![Method::POST])
        .finish()
        .expect("configuracion de rate limit valida (periodo y rafaga mayores que cero)");
    let config = Arc::new(config);

    // Libera la memoria de IPs que ya no cuentan.
    let limiter = config.limiter().clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        loop {
            tick.tick().await;
            limiter.retain_recent();
        }
    });
    config
}

fn too_many_requests(error: GovernorError) -> Response<Body> {
    match error {
        GovernorError::TooManyRequests { wait_time, .. } => Response::builder()
            .status(StatusCode::TOO_MANY_REQUESTS)
            .header(header::RETRY_AFTER, wait_time.to_string())
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Body::from("Demasiados intentos. Espere un momento e intente de nuevo."))
            .expect("respuesta 429 valida"),
        _ => Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Body::from("No se pudo procesar la solicitud."))
            .expect("respuesta 400 valida"),
    }
}

/// Capa lista para `MethodRouter::layer` / `Router::route_layer`.
pub fn rate_limit_layer(limiter: &Limiter) -> GovernorLayer<ClientIpExtractor, NoOpMiddleware, Body> {
    GovernorLayer::new(limiter.clone()).error_handler(too_many_requests)
}

// ---------------------------------------------------------------------------
// Cabeceras de seguridad, compresion, limite de cuerpo y trazas
// ---------------------------------------------------------------------------

pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; \
img-src 'self' data: https://*.supabase.co; \
style-src 'self' 'unsafe-inline'; \
script-src 'self'; \
connect-src 'self'; \
object-src 'none'; \
base-uri 'self'; \
form-action 'self'; \
frame-ancestors 'none'";

fn set(name: &'static str, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(HeaderName::from_static(name), HeaderValue::from_static(value))
}

/// Envuelve el router completo. `hsts` solo debe ser true cuando el sitio se sirve por HTTPS.
pub fn harden(app: Router, hsts: bool) -> Router {
    let app = app
        .layer(set("content-security-policy", CONTENT_SECURITY_POLICY))
        .layer(set("x-content-type-options", "nosniff"))
        .layer(set("x-frame-options", "DENY"))
        .layer(set("referrer-policy", "strict-origin-when-cross-origin"))
        .layer(set("permissions-policy", "camera=(), microphone=(), geolocation=(), payment=()"))
        .layer(set("cross-origin-opener-policy", "same-origin"));
    let app = if hsts {
        app.layer(set("strict-transport-security", "max-age=31536000; includeSubDomains"))
    } else {
        app
    };
    app.layer(RequestBodyLimitLayer::new(MAX_BODY_BYTES))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::ConnectInfo;
    use std::net::SocketAddr;

    fn request(header: Option<(&str, &str)>, peer: Option<&str>) -> Request<()> {
        let mut builder = Request::builder().uri("/");
        if let Some((k, v)) = header {
            builder = builder.header(k, v);
        }
        let mut req = builder.body(()).unwrap();
        if let Some(peer) = peer {
            let addr: SocketAddr = peer.parse().unwrap();
            req.extensions_mut().insert(ConnectInfo(addr));
        }
        req
    }

    #[test]
    fn parses_first_ip_of_a_list() {
        assert_eq!(ip_from_header_value("203.0.113.9, 10.0.0.1"), "203.0.113.9".parse().ok());
        assert_eq!(ip_from_header_value("2001:db8::1"), "2001:db8::1".parse().ok());
        assert_eq!(ip_from_header_value("no-es-ip"), None);
        assert_eq!(ip_from_header_value(""), None);
    }

    #[test]
    fn uses_configured_header_when_valid() {
        let ex = ClientIpExtractor::new(Some("cf-connecting-ip"));
        let req = request(Some(("cf-connecting-ip", "203.0.113.9")), Some("10.0.0.5:4000"));
        assert_eq!(ex.extract(&req).unwrap(), "203.0.113.9".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn falls_back_to_peer_when_header_missing_or_invalid() {
        let ex = ClientIpExtractor::new(Some("cf-connecting-ip"));
        let peer: IpAddr = "10.0.0.5".parse().unwrap();
        assert_eq!(ex.extract(&request(None, Some("10.0.0.5:4000"))).unwrap(), peer);
        let bad = request(Some(("cf-connecting-ip", "basura")), Some("10.0.0.5:4000"));
        assert_eq!(ex.extract(&bad).unwrap(), peer);
    }

    #[test]
    fn ignores_the_header_when_not_configured() {
        let ex = ClientIpExtractor::new(None);
        let req = request(Some(("cf-connecting-ip", "203.0.113.9")), Some("10.0.0.5:4000"));
        assert_eq!(ex.extract(&req).unwrap(), "10.0.0.5".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn fails_closed_without_any_ip() {
        let ex = ClientIpExtractor::new(Some("cf-connecting-ip"));
        assert!(ex.extract(&request(None, None)).is_err());
    }
}
