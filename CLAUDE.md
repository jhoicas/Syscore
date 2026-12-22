# CLAUDE.md: Syscore

## Empresa
SYSCORE S.A.S., Cali, Valle del Cauca, Colombia. No confundir con la firma homonima de Ecuador: no usar su informacion, marca ni datos.

## Objetivo
Rediseno del sitio web corporativo. Protagonista: **Desarrollo de Software a medida**, junto a Infraestructura TI, Soporte ISO, Seguridad Electronica/CCTV, Venta y Alquiler de equipos y Licenciamiento M365.

## Cobertura
Cali (Granada, El Peñon, San Fernando, Ciudad Jardin), Zona Industrial de Yumbo, Palmira y Jamundi.

## Stack
Rust (Axum) + Askama + HTMX + Tailwind v4 + Supabase (PostgreSQL con RLS + Storage).
Capas: `routes` -> `handlers` -> `services` (cache `Arc<RwLock<...>>` de `site_settings`, `services`, `page_sections`) -> `repositories` -> `models`.
Versiones alineadas: sqlx 0.9, tower-sessions-sqlx-store 0.16, tower-sessions 0.15, axum-login 0.19, axum 0.8, tower-governor 0.8. Cambiar una exige revisar las demas.

## Base de datos
Esquema en `migrations/` (`0001_init.sql`, `0002_seed_content.sql`, `0003_carousel_slides.sql`). RLS activo en todas las tablas: `anon` solo lee contenido activo; `admin_users`, `leads` y `media_assets` son exclusivas del backend. Puesta en marcha, Storage y verificación: `docs/supabase-setup.md`. Tras cualquier cambio de esquema o políticas, correr `docs/sql/rls_checks.sql`.

## Auth del CMS
`axum-login` + `tower-sessions` + `tower-sessions-sqlx-store`. Roles `owner` y `editor`. Cookies HttpOnly, Secure, SameSite=Strict.
- `owner`: todo, incluida la gestion de administradores (`/admin/users`).
- `editor`: edita contenido, servicios, secciones, media, leads y ajustes; **sin** permiso para gestionar usuarios administradores (403).

## Panel /admin
Askama + HTMX + Tailwind v4, estilo de `DESIGN.md`. Cada guardado de ajustes, servicios y secciones llama a `refresh_cache(&pool)`. Imagenes: trait `MediaStorage` (`SupabaseStorage` en produccion, `MemoryStorage` en pruebas), maximo 5 MiB, JPEG/PNG/WebP/AVIF validados por magic bytes y `alt_text` obligatorio. HTMX y `admin.js` se sirven desde `/static/js/` (self-hosted): la CSP no permite scripts ni manejadores en linea; una prueba lo vigila.

## Sitio publico
- Rutas canonicas: `/` y `/{slug}` de cada servicio activo (`/desarrollo-de-software`, ...). `/servicios/{slug}` redirige 301. Las rutas fijas (`/admin`, `/static`, `/healthz`, `/politica-de-datos`, `/sitemap.xml`, `/robots.txt`, `/llms.txt`) ganan al comodin; sus nombres son slugs reservados.
- Plantillas: `templates/public/{home,service,policy}.html` sobre `base.html`. Estilos en `static/css/site.css` (sin `<style>` ni `style=`), JS de portada en `static/js/home.js`, fuentes autoalojadas en `static/fonts/` (OFL, CSP `font-src 'self'`).
- Carrusel de portada: tabla `carousel_slides` (RLS: `anon` solo lee activas), editable en `/admin/carousel` (permiso de secciones; subir/bajar, activar, eliminar). Encabezado desde la seccion `carrusel`. Scroll-snap nativo en `site.css`; controles, indicadores, teclado y arrastre en `static/js/home.js`.
- Todo sale de la cache: `site_settings`, `services`, `page_sections` y `carousel_slides` (`hero`, `servicios_sitio`, `servicios_codigo`, `cobertura`, `silencio`, `pico_frase`, `software_pico`). Una seccion inactiva oculta su acto. Servicios en la columna "En sitio": `ON_SITE_SLUGS` en `handlers/public.rs`; el destacado cierra "En codigo".
- Micro-interacciones: `home.js` se carga en todas las paginas publicas (base.html). Boton iman `data-magnet` (escritorio con raton), indicador del carrusel con inercia `.rail__ink`, menu movil `data-menu-toggle` que crece desde el boton, barrido de carga en `.ph--img`/`.page__img` y envio con barra `data-progress`. En `/admin` (`admin.js` + `input.css`): interruptor `data-switch` (role=switch), eliminar con mantener para confirmar `data-hold-confirm` (el formulario usa `hx-trigger="hold-confirmed"`, sin `hx-confirm`) y subida con progreso real. Todo se apaga con `prefers-reduced-motion`. Spotlight: `spotlight()` (en `home.js` para el hero y en `admin.js` para `[data-spotlight]` del ingreso) crea un `<canvas class="spot">` solo con puntero fino y sin reduced-motion; ilumina las lineas reales (filetes, marcos y regla con marcas cada 14px), no una cuadricula.
- WhatsApp: componente `templates/components/whatsapp.html`; el enlace lo arma `SiteCache::whatsapp_link_for` (numero y mensaje de `site_settings`). SEO/GEO en `services/seo.rs` (JSON-LD `ProfessionalService` y `Service`, `@id` fijo `https://syscore.co/#organization`) y `handlers/seo.rs`.

## Seguridad
- `tower-governor` en `/admin/login` y `POST /api/leads`. IP real desde `CLIENT_IP_HEADER` (por defecto `cf-connecting-ip`).
- `SUPABASE_SERVICE_ROLE_KEY` solo en el backend. Nunca en plantillas, JS ni respuestas.
- Casilla de autorizacion de datos **sin premarcar** (Ley 1581 de 2012, Colombia), con registro de fecha.
- Secretos solo en `.env` (ignorado por git). `.env.example` sin valores reales.

## scroll-craft
- `static/engine/scrollcraft.js` y `static/engine/scrollcraft.css` son inmutables: no se editan. Se tematiza con tokens `--sc-*`.
- Animar solo con `--sc-p`. Comportamiento a medida va en el HTML/JS de la pagina, no en el motor.
- Workspace en `scrollcraft-work/` (resuelto por `.scrollcraft.json`). Prototipos en `scrollcraft-work/builds/`.
- Hallmark se usa bajo demanda; no se instala su hook.

## Anti-slop (estricto)
Prohibido:
- `Inter` o `Roboto` como fuente principal.
- Degradados purpura-azul y texto con degradado.
- Tarjetas anidadas.
- Contadores tipo `01/06`.
- Guiones largos (el caracter raya) en texto visible. Usar punto, coma, dos puntos o parentesis.
- Testimonios, cifras o estadisticas inventadas. Solo datos reales verificables.

Reglas de sistema: maximo 2 familias tipograficas; 6 tokens de color por rol + 1 acento; ritmo base de 4px. Ver `DESIGN.md`.

## Diseno responsivo (mobile-first, obligatorio)
Toda vista publica y de `/admin` se disena primero para movil y se amplia con breakpoints. Antes de dar una vista por terminada, verificar en **movil ~390px, tableta ~768px y escritorio ~1440px**: sin desborde horizontal de la pagina (las tablas anchas hacen scroll dentro de su contenedor), formularios en una columna en movil y dos en escritorio, menu colapsable en movil, y botones, campos y enlaces de accion con area tactil de al menos 44px.

## Convenciones
- Idioma del sitio: espanol de Colombia (`es-CO`). Un solo rotulo de accion principal en todo el sitio.
- HTML real y semantico; nunca texto dentro de imagenes.
- Esqueletos Rust sin verificar compilacion hasta instalar la toolchain (`rustup`); correr `cargo check` primero.
