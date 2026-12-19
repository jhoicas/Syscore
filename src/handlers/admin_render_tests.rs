//! Renderiza cada vista del panel con datos de ejemplo: detecta errores de plantilla, de escape y de permisos en la barra.
//! Si `SYSCORE_RENDER_DIR` esta definida, deja el HTML ahi para revisarlo en el navegador.
use super::admin::DashboardTemplate;
use super::admin_carousel::{CarouselTemplate, SlideFormTemplate, SlideRowTemplate};
use super::admin_content::*;
use super::admin_media::{MediaTemplate, MediaView};
use super::admin_people::*;
use super::admin_settings::{SettingsTemplate, SettingsView};
use super::admin_ui::Shell;
use crate::auth::AdminUser;
use crate::models::{CarouselSlide, Lead, MediaAsset, PageSection, Service, SiteSettings};
use crate::repositories::admin_users::AdminUserRow;
use askama::Template;
use time::OffsetDateTime;
use uuid::Uuid;

fn user(role: &str) -> AdminUser {
    AdminUser::from_row(AdminUserRow {
        id: Uuid::nil(),
        email: "yo@syscore.co".into(),
        password_hash: "x".into(),
        full_name: "Ana <b>Pérez</b>".into(),
        role: role.into(),
        is_active: true,
        created_at: OffsetDateTime::UNIX_EPOCH,
    })
    .unwrap()
}

fn at() -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(1_797_694_800).unwrap()
}

fn service(title: &str, active: bool) -> Service {
    Service {
        id: Uuid::new_v4(),
        title: title.into(),
        slug: "desarrollo-de-software".into(),
        summary: "Resumen".into(),
        body: "Cuerpo".into(),
        icon: None,
        image_url: Some("https://x.supabase.co/a.webp".into()),
        is_featured: true,
        sort_order: 10,
        is_active: active,
        seo_title: None,
        seo_description: None,
        updated_at: at(),
    }
}

fn asset() -> MediaAsset {
    MediaAsset {
        id: Uuid::new_v4(),
        url: "https://x.supabase.co/storage/v1/object/public/syscore-media/uploads/2026/a.webp".into(),
        storage_path: "uploads/2026/a.webp".into(),
        mime_type: "image/webp".into(),
        size_bytes: 123_456,
        alt_text: "Rack con \"cables\" <ordenados>".into(),
        uploaded_by: None,
        created_at: at(),
    }
}

fn lead(status: &str, phone: Option<&str>) -> LeadView {
    let lead = Lead {
        id: Uuid::new_v4(),
        full_name: "Carlos Gómez".into(),
        email: Some("carlos@empresa.co".into()),
        phone: phone.map(Into::into),
        service_interest: Some("Desarrollo de software".into()),
        message: Some("Necesito <script>alert(1)</script> una cotización".into()),
        status: status.into(),
        consent_accepted: true,
        consent_timestamp: at(),
        created_at: at(),
    };
    super::admin_people::LeadView::for_test(lead)
}

fn save(name: &str, html: &str) {
    if let Ok(dir) = std::env::var("SYSCORE_RENDER_DIR") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/{name}.html"), html).unwrap();
    }
}

#[test]
fn every_admin_view_renders_and_escapes_user_text() {
    let owner = user("owner");

    let html = DashboardTemplate {
        shell: Shell::new(&owner, "panel"),
        new_leads: 3,
        active_services: 6,
        media_count: 12,
        whatsapp_display: "+57 318 470 5573".into(),
        wa_link: "https://wa.me/573184705573".into(),
    }
    .render()
    .unwrap();
    assert!(html.contains("+57 318 470 5573") && html.contains("Solicitudes nuevas"));
    assert!(html.contains("Ana &#60;b&#62;Pérez") || html.contains("Ana &lt;b&gt;"), "el nombre debe escaparse");
    assert!(html.contains("/static/js/htmx.min.js") && html.contains(r#""allowEval":false"#));
    save("dashboard", &html);

    let settings = SiteSettings {
        id: 1,
        company_name: "SYSCORE S.A.S.".into(),
        whatsapp_number: "573184705573".into(),
        whatsapp_default_message: "Hola, quiero información".into(),
        address: String::new(),
        email: "c@syscore.co".into(),
        city: "Cali".into(),
        social_links: serde_json::json!({"instagram": "https://instagram.com/syscore"}),
        hero_title: "Software a medida".into(),
        hero_subtitle: "Para empresas".into(),
        data_policy_text: "Autorizo".into(),
        updated_at: at(),
    };
    let html = SettingsTemplate { shell: Shell::new(&owner, "settings"), f: SettingsView::from(&settings) }.render().unwrap();
    assert!(html.contains(r#"name="whatsapp_number" value="573184705573""#));
    assert!(html.contains("https://instagram.com/syscore") && html.contains(r#"hx-post="/admin/settings""#));
    save("settings", &html);

    let services = vec![service("Desarrollo de software", true), service("Soporte ISO", false)];
    let html = ServicesTemplate { shell: Shell::new(&owner, "services"), services: services.clone() }.render().unwrap();
    // Interruptor de is_active: un estado por fila, legible por lectores de pantalla.
    assert!(html.contains(r#"role="switch""#) && html.contains(r#"aria-checked="true""#) && html.contains(r#"aria-checked="false""#) && html.contains("overflow-x-auto"));
    save("services", &html);
    let row = ServiceRowTemplate { s: services[0].clone() }.render().unwrap();
    assert!(row.starts_with("<tr id=\"service-"));

    let html = ServiceFormTemplate {
        shell: Shell::new(&owner, "services"),
        f: (&services[0]).into(),
        id: Some(services[0].id),
        media: vec![asset()],
    }
    .render()
    .unwrap();
    assert!(html.contains("data-pick-url") && html.contains("Rack con &#34;cables&#34;"), "alt escapado en atributos");
    assert!(html.contains(&format!(r#"hx-post="/admin/services/{}""#, services[0].id)));
    save("service_form", &html);
    let html = ServiceFormTemplate { shell: Shell::new(&owner, "services"), f: Default::default(), id: None, media: vec![] }.render().unwrap();
    assert!(html.contains(r#"hx-post="/admin/services""#) && html.contains("Crear servicio"));

    let section = PageSection {
        id: Uuid::new_v4(),
        section_key: "acto_servicios".into(),
        title: "Servicios".into(),
        subtitle: None,
        body: "Texto".into(),
        cta_label: Some("Escribir por WhatsApp".into()),
        cta_url: None,
        image_url: None,
        sort_order: 20,
        is_active: true,
        updated_at: at(),
    };
    let html = SectionsTemplate { shell: Shell::new(&owner, "sections"), sections: vec![section.clone()] }.render().unwrap();
    assert!(html.contains("acto_servicios"));
    save("sections", &html);
    let html = SectionFormTemplate { shell: Shell::new(&owner, "sections"), f: (&section).into(), id: Some(section.id), media: vec![] }.render().unwrap();
    assert!(html.contains("readonly"), "la clave de una sección existente no se edita");
    save("section_form", &html);
    let html = SectionFormTemplate { shell: Shell::new(&owner, "sections"), f: Default::default(), id: None, media: vec![] }.render().unwrap();
    assert!(html.contains(r#"name="section_key""#));

    let slide = |title: &str, active: bool| CarouselSlide {
        id: Uuid::new_v4(),
        eyebrow: "Infra".into(),
        title: title.into(),
        body: "Texto".into(),
        image_url: Some("https://x.supabase.co/a.webp".into()),
        alt_text: "Rack \"limpio\" <ordenado>".into(),
        cta_label: None,
        cta_url: None,
        sort_order: 10,
        is_active: active,
        updated_at: at(),
    };
    let slides = vec![slide("Infraestructura <b>TI</b>", true), slide("Oculta", false)];
    let html = CarouselTemplate { shell: Shell::new(&owner, "carousel"), slides: slides.clone() }.render().unwrap();
    assert!(html.contains(r#"role="switch""#) && html.contains(r#"aria-checked="true""#) && html.contains(r#"aria-checked="false""#) && html.contains("overflow-x-auto"));
    // Eliminar exige mantener presionado: el formulario solo se envia con el evento que dispara admin.js.
    assert!(html.contains("Subir") && html.contains("Bajar") && html.contains("data-hold-confirm") && html.contains(r#"hx-trigger="hold-confirmed""#));
    assert!(!html.contains("hx-confirm"), "el dialogo nativo se reemplaza por mantener para confirmar");
    assert!(!html.contains("<b>TI</b>"), "titulo escapado");
    save("carousel", &html);
    assert!(SlideRowTemplate { s: slides[0].clone() }.render().unwrap().starts_with("<tr id=\"slide-"));
    let html = SlideFormTemplate { shell: Shell::new(&owner, "carousel"), f: (&slides[0]).into(), id: Some(slides[0].id), media: vec![asset()] }.render().unwrap();
    for field in ["eyebrow", "title", "body", "image_url", "alt_text", "cta_label", "cta_url", "sort_order", "is_active"] {
        assert!(html.contains(&format!(r#"name="{field}""#)), "falta el campo {field}");
    }
    assert!(html.contains("data-pick-alt") && html.contains(&format!(r#"hx-post="/admin/carousel/{}""#, slides[0].id)));
    save("carousel_form", &html);
    let html = SlideFormTemplate { shell: Shell::new(&owner, "carousel"), f: Default::default(), id: None, media: vec![] }.render().unwrap();
    assert!(html.contains(r#"hx-post="/admin/carousel""#) && html.contains("Crear diapositiva"));

    let html = MediaTemplate { shell: Shell::new(&owner, "media"), items: vec![MediaView::from(asset())] }.render().unwrap();
    assert!(html.contains(r#"hx-encoding="multipart/form-data""#) && html.contains("data-hold-confirm") && html.contains(r#"hx-trigger="hold-confirmed""#));
    assert!(html.contains("data-progress"), "la subida muestra su avance en el boton");
    assert!(!html.contains("<ordenados>"), "alt_text escapado");
    save("media", &html);

    let tabs = vec![
        StatusTab { key: "", label: "Todas", count: 2, current: true },
        StatusTab { key: "nuevo", label: "Nuevas", count: 1, current: false },
    ];
    let html = LeadsTemplate {
        shell: Shell::new(&owner, "leads"),
        leads: vec![lead("nuevo", Some("318 470 5573")), lead("cerrado", None)],
        tabs,
    }
    .render()
    .unwrap();
    assert!(html.contains("https://wa.me/573184705573?text="), "abre chat directo con el lead");
    assert!(html.contains("19/12/2026 10:40"), "fecha de consentimiento en hora de Colombia");
    assert!(html.contains("Autorización de datos aceptada"));
    assert!(!html.contains("<script>alert(1)"), "el mensaje del lead se escapa");
    assert!(html.contains("Marcar contactada") && html.contains("Cerrar"));
    save("leads", &html);

    let users = vec![
        UserView { id: Uuid::nil(), email: "yo@syscore.co".into(), full_name: "Yo".into(), role_label: "Propietario", is_active: true, is_self: true, created: "01/01/2026 08:00".into() },
        UserView { id: Uuid::new_v4(), email: "ed@syscore.co".into(), full_name: "Ed".into(), role_label: "Editor", is_active: true, is_self: false, created: "01/01/2026 08:00".into() },
    ];
    let html = UsersTemplate { shell: Shell::new(&owner, "users"), users, min_password: 12 }.render().unwrap();
    assert_eq!(html.matches("Desactivar").count(), 1, "el propietario no ve el botón para desactivarse a sí mismo");
    assert!(html.contains(r#"minlength="12""#));
    save("users", &html);
}

#[test]
fn navigation_shows_administrators_only_to_the_owner() {
    let nav = |role: &str| Shell::new(&user(role), "panel").nav.iter().map(|n| n.href).collect::<Vec<_>>();
    assert!(nav("owner").contains(&"/admin/users"));
    assert!(!nav("editor").contains(&"/admin/users"));
    for item in ["/admin/settings", "/admin/services", "/admin/sections", "/admin/carousel", "/admin/media", "/admin/leads"] {
        assert!(nav("editor").contains(&item), "el editor ve {item}");
    }
    let html = DashboardTemplate {
        shell: Shell::new(&user("editor"), "panel"),
        new_leads: 0,
        active_services: 0,
        media_count: 0,
        whatsapp_display: String::new(),
        wa_link: String::new(),
    }
    .render()
    .unwrap();
    assert!(!html.contains("/admin/users") && html.contains("Sin configurar"));
    assert!(html.contains(r#"aria-current="page""#));
}

#[test]
fn layout_is_responsive_with_a_collapsible_menu() {
    let html = DashboardTemplate {
        shell: Shell::new(&user("owner"), "panel"),
        new_leads: 0,
        active_services: 0,
        media_count: 0,
        whatsapp_display: String::new(),
        wa_link: String::new(),
    }
    .render()
    .unwrap();
    assert!(html.contains("data-nav-toggle") && html.contains(r#"aria-expanded="false""#));
    assert!(html.contains(r#"id="admin-nav" class="hidden"#) || html.contains("hidden border-b"), "menú oculto en móvil");
    assert!(html.contains("lg:block") && html.contains("lg:grid-cols-"), "barra lateral fija en escritorio");
    assert!(html.contains("viewport"));
}
