use askama::Template;
use axum::response::Html;

#[derive(Template)]
#[template(path = "public/home.html")]
pub struct HomeTemplate;

pub async fn home() -> Html<String> {
    Html(HomeTemplate.render().unwrap_or_default())
}
