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
Esquema en `migrations/` (`0001_init.sql`, `0002_seed_content.sql`). RLS activo en todas las tablas: `anon` solo lee contenido activo; `admin_users`, `leads` y `media_assets` son exclusivas del backend. Puesta en marcha, Storage y verificación: `docs/supabase-setup.md`. Tras cualquier cambio de esquema o políticas, correr `docs/sql/rls_checks.sql`.

## Auth del CMS
`axum-login` + `tower-sessions` + `tower-sessions-sqlx-store`. Roles `owner` y `editor`. Cookies HttpOnly, Secure, SameSite=Strict.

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

## Convenciones
- Idioma del sitio: espanol de Colombia (`es-CO`). Un solo rotulo de accion principal en todo el sitio.
- HTML real y semantico; nunca texto dentro de imagenes.
- Esqueletos Rust sin verificar compilacion hasta instalar la toolchain (`rustup`); correr `cargo check` primero.
