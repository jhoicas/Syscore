-- Esquema base de Syscore. RLS activo: el navegador (anon) solo lee contenido
-- publicado y solo inserta leads. El backend usa service_role (omite RLS).
create extension if not exists pgcrypto;

create table admin_users (
  id uuid primary key default gen_random_uuid(),
  email text not null unique,
  password_hash text not null,
  role text not null check (role in ('owner','editor')),
  created_at timestamptz not null default now()
);

create table site_settings (
  key text primary key,
  value text not null,
  updated_at timestamptz not null default now()
);

create table services (
  id uuid primary key default gen_random_uuid(),
  slug text not null unique,
  title text not null,
  summary text not null default '',
  body text not null default '',
  sort_order int not null default 0,
  published boolean not null default false,
  updated_at timestamptz not null default now()
);

create table page_sections (
  id uuid primary key default gen_random_uuid(),
  page text not null,
  key text not null,
  body text not null default '',
  sort_order int not null default 0,
  published boolean not null default true,
  unique (page, key)
);

create table media_assets (
  id uuid primary key default gen_random_uuid(),
  bucket text not null default 'syscore-media',
  path text not null,
  alt text not null default '',
  mime text,
  created_at timestamptz not null default now()
);

create table leads (
  id uuid primary key default gen_random_uuid(),
  name text not null,
  email text,
  phone text,
  message text,
  source text,
  data_consent boolean not null check (data_consent = true), -- Ley 1581 de 2012
  consent_at timestamptz not null default now(),
  created_at timestamptz not null default now()
);

alter table admin_users   enable row level security;
alter table site_settings enable row level security;
alter table services      enable row level security;
alter table page_sections enable row level security;
alter table media_assets  enable row level security;
alter table leads         enable row level security;

-- admin_users y leads: sin politicas para anon/authenticated => solo service_role.
create policy "public read settings" on site_settings for select to anon using (true);
create policy "public read services" on services for select to anon using (published);
create policy "public read sections" on page_sections for select to anon using (published);
create policy "public read media"    on media_assets for select to anon using (true);
