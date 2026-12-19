use askama::Template;
use axum::response::Html;

#[derive(Template)]
#[template(path = "admin/login.html")]
pub struct LoginTemplate;

pub async fn login_form() -> Html<String> {
    Html(LoginTemplate.render().unwrap_or_default())
}
