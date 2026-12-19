-- =============================================================================
-- Syscore: esquema base (PostgreSQL / Supabase)
--
-- Modelo de acceso:
--   * El backend Rust se conecta con DATABASE_URL (rol postgres o service_role,
--     ambos omiten RLS). Toda escritura y toda lectura sensible pasa por el.
--   * Los roles `anon` y `authenticated` (los que expone la API REST de
--     Supabase) solo pueden LEER contenido publico activo. No tienen ningun
--     privilegio sobre admin_users, leads ni media_assets.
--   * RLS esta activo en TODAS las tablas. Ademas se revocan los privilegios de
--     tabla a anon/authenticated (defensa en profundidad: si alguien desactiva
--     RLS por error, siguen sin poder leer).
--
-- No usa extensiones: gen_random_uuid() es nativo desde PostgreSQL 13.
-- =============================================================================

-- Los roles anon/authenticated/service_role existen en Supabase. En una base
-- local de pruebas se crean vacios para que las politicas se puedan probar.
do $$
begin
  if not exists (select 1 from pg_roles where rolname = 'anon')          then create role anon nologin; end if;
  if not exists (select 1 from pg_roles where rolname = 'authenticated') then create role authenticated nologin; end if;
  if not exists (select 1 from pg_roles where rolname = 'service_role')  then create role service_role nologin bypassrls; end if;
end
$$;

-- ---------------------------------------------------------------------------
-- Utilidad: updated_at automatico
-- ---------------------------------------------------------------------------
create or replace function public.set_updated_at()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
  new.updated_at = now();
  return new;
end;
$$;

-- ---------------------------------------------------------------------------
-- admin_users: usuarios del CMS. Solo backend.
-- ---------------------------------------------------------------------------
create table public.admin_users (
  id            uuid        primary key default gen_random_uuid(),
  email         text        not null,
  password_hash text        not null,
  full_name     text        not null,
  role          text        not null,
  is_active     boolean     not null default true,
  created_at    timestamptz not null default now(),
  updated_at    timestamptz not null default now(),
  constraint admin_users_email_unique unique (email),
  constraint admin_users_email_lowercase check (email = lower(email)),
  constraint admin_users_email_format check (email ~ '^[^@\s]+@[^@\s]+\.[^@\s]+$'),
  constraint admin_users_role_check check (role in ('owner', 'editor')),
  constraint admin_users_full_name_len check (char_length(btrim(full_name)) between 1 and 200)
);
comment on table public.admin_users is 'Usuarios del CMS. Sin politicas publicas: acceso exclusivo del backend.';
comment on column public.admin_users.password_hash is 'Hash Argon2id en formato PHC. Nunca contrasenas en claro.';

create trigger admin_users_set_updated_at
  before update on public.admin_users
  for each row execute function public.set_updated_at();

-- ---------------------------------------------------------------------------
-- site_settings: registro unico (id = 1)
-- ---------------------------------------------------------------------------
create table public.site_settings (
  id                       smallint    primary key default 1,
  company_name             text        not null,
  whatsapp_number          text        not null,
  whatsapp_default_message text        not null,
  address                  text        not null default '',
  email                    text        not null,
  city                     text        not null,
  social_links             jsonb       not null default '{}'::jsonb,
  hero_title               text        not null,
  hero_subtitle            text        not null,
  data_policy_text         text        not null,
  updated_at               timestamptz not null default now(),
  constraint site_settings_singleton check (id = 1),
  -- Formato internacional sin "+" ni espacios, como exige wa.me
  constraint site_settings_whatsapp_format check (whatsapp_number ~ '^[0-9]{8,15}$'),
  constraint site_settings_social_links_object check (jsonb_typeof(social_links) = 'object')
);
comment on table public.site_settings is 'Configuracion global del sitio. Una sola fila (id = 1).';

create trigger site_settings_set_updated_at
  before update on public.site_settings
  for each row execute function public.set_updated_at();

-- ---------------------------------------------------------------------------
-- services
-- ---------------------------------------------------------------------------
create table public.services (
  id              uuid        primary key default gen_random_uuid(),
  title           text        not null,
  slug            text        not null,
  summary         text        not null,
  body            text        not null default '',
  icon            text,
  image_url       text,
  is_featured     boolean     not null default false,
  sort_order      integer     not null default 0,
  is_active       boolean     not null default true,
  seo_title       text,
  seo_description text,
  updated_at      timestamptz not null default now(),
  constraint services_slug_unique unique (slug),
  constraint services_slug_format check (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),
  constraint services_title_len check (char_length(btrim(title)) between 1 and 200),
  constraint services_seo_description_len check (seo_description is null or char_length(seo_description) <= 320)
);
comment on column public.services.is_featured is 'Servicio destacado (protagonista: desarrollo de software a medida).';

create index services_public_order_idx on public.services (sort_order) where is_active;

create trigger services_set_updated_at
  before update on public.services
  for each row execute function public.set_updated_at();

-- ---------------------------------------------------------------------------
-- page_sections: bloques editables de la portada (actos de scroll-craft)
--   Convencion: body admite saltos de linea; cuando cta_url es NULL el
--   backend arma el enlace de WhatsApp desde site_settings.
-- ---------------------------------------------------------------------------
create table public.page_sections (
  id          uuid        primary key default gen_random_uuid(),
  section_key text        not null,
  title       text        not null,
  subtitle    text,
  body        text        not null default '',
  cta_label   text,
  cta_url     text,
  image_url   text,
  sort_order  integer     not null default 0,
  is_active   boolean     not null default true,
  updated_at  timestamptz not null default now(),
  constraint page_sections_key_unique unique (section_key),
  constraint page_sections_key_format check (section_key ~ '^[a-z0-9]+(_[a-z0-9]+)*$')
);

create index page_sections_public_order_idx on public.page_sections (sort_order) where is_active;

create trigger page_sections_set_updated_at
  before update on public.page_sections
  for each row execute function public.set_updated_at();

-- ---------------------------------------------------------------------------
-- media_assets: registro de archivos subidos a Storage. Solo backend.
-- ---------------------------------------------------------------------------
create table public.media_assets (
  id           uuid        primary key default gen_random_uuid(),
  url          text        not null,
  storage_path text        not null,
  mime_type    text        not null,
  size_bytes   bigint      not null,
  alt_text     text        not null,
  uploaded_by  uuid        references public.admin_users (id) on delete set null,
  created_at   timestamptz not null default now(),
  constraint media_assets_storage_path_unique unique (storage_path),
  constraint media_assets_alt_text_required check (char_length(btrim(alt_text)) > 0),
  constraint media_assets_mime_check check (mime_type in ('image/jpeg', 'image/png', 'image/webp', 'image/avif')),
  constraint media_assets_size_check check (size_bytes > 0)
);
comment on table public.media_assets is 'Sin lectura publica: uploaded_by expondria ids de administradores. El sitio usa image_url de cada contenido.';

create index media_assets_uploaded_by_idx on public.media_assets (uploaded_by);
create index media_assets_created_at_idx  on public.media_assets (created_at desc);

-- ---------------------------------------------------------------------------
-- leads: solicitudes de contacto. Solo backend (rate limit en Rust).
--   Ley 1581 de 2012: la autorizacion de datos es obligatoria y se registra
--   con fecha y hora.
-- ---------------------------------------------------------------------------
create table public.leads (
  id                uuid        primary key default gen_random_uuid(),
  full_name         text        not null,
  email             text,
  phone             text,
  service_interest  text,
  message           text,
  status            text        not null default 'nuevo',
  consent_accepted  boolean     not null,
  consent_timestamp timestamptz not null default now(),
  created_at        timestamptz not null default now(),
  constraint leads_consent_required check (consent_accepted = true),
  constraint leads_status_check check (status in ('nuevo', 'contactado', 'cerrado')),
  constraint leads_contact_required check (
    coalesce(btrim(email), '') <> '' or coalesce(btrim(phone), '') <> ''
  ),
  constraint leads_full_name_len check (char_length(btrim(full_name)) between 1 and 200),
  constraint leads_email_len check (email is null or char_length(email) <= 254),
  constraint leads_phone_len check (phone is null or char_length(phone) <= 32),
  constraint leads_service_interest_len check (service_interest is null or char_length(service_interest) <= 200),
  constraint leads_message_len check (message is null or char_length(message) <= 4000)
);
comment on column public.leads.consent_timestamp is 'Momento en que la persona acepto el tratamiento de datos (Ley 1581 de 2012).';

create index leads_status_idx     on public.leads (status);
create index leads_created_at_idx on public.leads (created_at desc);

-- ---------------------------------------------------------------------------
-- RLS: activo en todas las tablas
-- ---------------------------------------------------------------------------
alter table public.admin_users   enable row level security;
alter table public.site_settings enable row level security;
alter table public.services      enable row level security;
alter table public.page_sections enable row level security;
alter table public.media_assets  enable row level security;
alter table public.leads         enable row level security;

-- Privilegios: partir de cero para los roles de la API publica
revoke all on public.admin_users, public.site_settings, public.services,
              public.page_sections, public.media_assets, public.leads
  from anon, authenticated;

-- Lectura publica minima, solo contenido de presentacion
grant select on public.site_settings, public.services, public.page_sections
  to anon, authenticated;

create policy site_settings_public_read on public.site_settings
  for select to anon, authenticated
  using (true);

create policy services_public_read on public.services
  for select to anon, authenticated
  using (is_active = true);

create policy page_sections_public_read on public.page_sections
  for select to anon, authenticated
  using (is_active = true);

-- admin_users, media_assets y leads: sin politicas = nadie salvo el backend.
