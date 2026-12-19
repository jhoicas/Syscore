-- =============================================================================
-- Syscore: carrusel tecnico de la portada (editable desde /admin/carousel)
--
-- Aplicar DESPUES de 0001 y 0002. Luego correr docs/sql/rls_checks.sql.
-- Es idempotente: se puede volver a ejecutar sin duplicar el contenido inicial.
--
-- RLS activo: anon y authenticated solo LEEN diapositivas activas. Escribir
-- (crear, editar, ordenar, borrar) es exclusivo del backend.
-- =============================================================================

create table if not exists public.carousel_slides (
  id         uuid        primary key default gen_random_uuid(),
  eyebrow    text        not null default '',
  title      text        not null,
  body       text        not null default '',
  image_url  text,
  alt_text   text        not null default '',
  cta_label  text,
  cta_url    text,
  sort_order integer     not null default 0,
  is_active  boolean     not null default true,
  updated_at timestamptz not null default now(),
  constraint carousel_slides_title_len   check (char_length(btrim(title)) between 1 and 120),
  constraint carousel_slides_eyebrow_len check (char_length(eyebrow) <= 40),
  constraint carousel_slides_body_len    check (char_length(body) <= 400),
  constraint carousel_slides_alt_len     check (char_length(alt_text) <= 200),
  -- Accesibilidad: una imagen sin texto alternativo no se guarda.
  constraint carousel_slides_alt_required check (image_url is null or char_length(btrim(alt_text)) > 0)
);

comment on table public.carousel_slides is 'Diapositivas del carrusel de la portada. Lectura publica solo de las activas.';
comment on column public.carousel_slides.cta_url is 'NULL con cta_label definido: el backend arma un enlace de WhatsApp contextual con el titulo.';

create index if not exists carousel_slides_public_order_idx
  on public.carousel_slides (sort_order) where is_active;

drop trigger if exists carousel_slides_set_updated_at on public.carousel_slides;
create trigger carousel_slides_set_updated_at
  before update on public.carousel_slides
  for each row execute function public.set_updated_at();

-- RLS y privilegios: partir de cero y abrir solo la lectura de lo activo.
alter table public.carousel_slides enable row level security;
revoke all on public.carousel_slides from anon, authenticated;
grant select on public.carousel_slides to anon, authenticated;

drop policy if exists carousel_slides_public_read on public.carousel_slides;
create policy carousel_slides_public_read on public.carousel_slides
  for select to anon, authenticated
  using (is_active = true);

-- ---------------------------------------------------------------------------
-- Encabezado del carrusel: seccion editable desde /admin/sections (clave `carrusel`).
-- ---------------------------------------------------------------------------
insert into public.page_sections (section_key, title, subtitle, body, sort_order, is_active)
values ('carrusel', 'Pilares de ingeniería', 'Lo que construimos y mantenemos', '', 65, true)
on conflict (section_key) do nothing;

-- ---------------------------------------------------------------------------
-- Contenido inicial: los seis pilares, con el titulo y el resumen reales de cada
-- servicio (tabla services), sin cifras ni casos inventados. Solo se siembra si la
-- tabla esta vacia. Sin imagen: se sube desde /admin/media y el espacio queda
-- como placeholder sobrio.
-- ---------------------------------------------------------------------------
insert into public.carousel_slides (eyebrow, title, body, cta_label, cta_url, sort_order)
select v.eyebrow, s.title, left(s.summary, 400), 'Ver el servicio', '/' || s.slug, v.sort_order
from (values
  ('Software',        'desarrollo-de-software',         10),
  ('Soporte',         'soporte-ti-mesa-de-ayuda',       20),
  ('Infraestructura', 'infraestructura-ti-redes',       30),
  ('Seguridad',       'seguridad-electronica-cctv',     40),
  ('Equipos',         'equipos-empresariales',          50),
  ('Microsoft 365',   'licenciamiento-microsoft-365',   60)
) as v(eyebrow, slug, sort_order)
join public.services s on s.slug = v.slug
where not exists (select 1 from public.carousel_slides);
