/// TODO: generar desde `services` y paginas publicadas.
pub async fn sitemap() -> ([(&'static str, &'static str); 1], String) {
    ([("content-type", "application/xml")], String::from("<urlset/>"))
}

pub async fn robots() -> String {
    "User-agent: *\nDisallow: /admin\nDisallow: /api\n".to_string()
}
