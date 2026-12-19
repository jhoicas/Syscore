-- =============================================================================
-- Pruebas de seguridad del esquema (RLS, privilegios y restricciones)
--
-- Ejecutar DESPUES de aplicar 0001, 0002 y 0003, con un rol que pueda hacer SET ROLE
-- (postgres en Supabase o en una base local):
--
--   psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f docs/sql/rls_checks.sql
--
-- Cada prueba imprime OK o aborta con la prueba que fallo. Las filas de prueba
-- llevan el prefijo "tmp-" y se borran al final. No toca datos reales.
-- =============================================================================

-- Ejecuta `stmt` con el rol indicado y exige que falle con `expected_state`
create function pg_temp.expect_error(role_name text, stmt text, expected_state text, label text)
returns void language plpgsql as $$
declare got text := 'sin error';
begin
  begin
    execute format('set local role %I', role_name);
    execute stmt;
  exception when others then
    got := sqlstate;
  end;
  reset role;
  if got <> expected_state then
    raise exception 'FALLO [%]: se esperaba sqlstate %, se obtuvo %', label, expected_state, got;
  end if;
  raise notice 'OK  %', label;
end $$;

-- Ejecuta un `select count(*)` con el rol indicado y exige el conteo esperado
create function pg_temp.expect_count(role_name text, stmt text, expected bigint, label text)
returns void language plpgsql as $$
declare got bigint;
begin
  execute format('set local role %I', role_name);
  execute stmt into got;
  reset role;
  if got <> expected then
    raise exception 'FALLO [%]: se esperaban % filas, se obtuvieron %', label, expected, got;
  end if;
  raise notice 'OK  %', label;
end $$;

-- Datos temporales: un servicio y una seccion inactivos
insert into public.services (title, slug, summary, is_active)
  values ('tmp inactivo', 'tmp-inactivo', 'tmp', false);
insert into public.page_sections (section_key, title, is_active)
  values ('tmp_inactiva', 'tmp', false);
insert into public.carousel_slides (title, is_active)
  values ('tmp inactiva', false);

do $$
declare r text;
begin
  -- 1. Tablas privadas: ni anon ni authenticated pueden leer ni escribir (42501)
  foreach r in array array['anon', 'authenticated'] loop
    perform pg_temp.expect_error(r, 'select count(*) from public.admin_users', '42501', r || ' no lee admin_users');
    perform pg_temp.expect_error(r, 'select count(*) from public.leads',       '42501', r || ' no lee leads');
    perform pg_temp.expect_error(r, 'select count(*) from public.media_assets','42501', r || ' no lee media_assets');
    perform pg_temp.expect_error(r, $s$insert into public.leads (full_name, email, consent_accepted) values ('x','x@x.co',true)$s$, '42501', r || ' no inserta leads');
    perform pg_temp.expect_error(r, $s$insert into public.admin_users (email,password_hash,full_name,role) values ('a@b.co','h','n','owner')$s$, '42501', r || ' no inserta admin_users');
    perform pg_temp.expect_error(r, $s$update public.leads set status = 'cerrado'$s$, '42501', r || ' no actualiza leads');
    perform pg_temp.expect_error(r, 'delete from public.leads', '42501', r || ' no borra leads');
  end loop;

  -- 2. Contenido publico: solo lectura, y solo lo activo
  foreach r in array array['anon', 'authenticated'] loop
    perform pg_temp.expect_count(r, $s$select count(*) from public.services where slug = 'tmp-inactivo'$s$, 0, r || ' no ve servicios inactivos');
    perform pg_temp.expect_count(r, $s$select count(*) from public.services$s$, 6, r || ' ve los 6 servicios activos');
    perform pg_temp.expect_count(r, $s$select count(*) from public.page_sections where section_key = 'tmp_inactiva'$s$, 0, r || ' no ve secciones inactivas');
    perform pg_temp.expect_count(r, $s$select count(*) from public.site_settings$s$, 1, r || ' lee site_settings');
    perform pg_temp.expect_error(r, $s$insert into public.services (title,slug,summary) values ('t','tmp-x','t')$s$, '42501', r || ' no inserta services');
    perform pg_temp.expect_error(r, $s$update public.services set title = 'hack'$s$, '42501', r || ' no actualiza services');
    perform pg_temp.expect_error(r, $s$update public.site_settings set whatsapp_number = '573000000000'$s$, '42501', r || ' no actualiza site_settings');
    perform pg_temp.expect_error(r, $s$delete from public.page_sections$s$, '42501', r || ' no borra page_sections');
    -- carousel_slides (0003): solo lectura de lo activo
    perform pg_temp.expect_count(r, $s$select count(*) from public.carousel_slides where title = 'tmp inactiva'$s$, 0, r || ' no ve diapositivas inactivas');
    perform pg_temp.expect_error(r, $s$insert into public.carousel_slides (title) values ('hack')$s$, '42501', r || ' no inserta carousel_slides');
    perform pg_temp.expect_error(r, $s$update public.carousel_slides set title = 'hack'$s$, '42501', r || ' no actualiza carousel_slides');
    perform pg_temp.expect_error(r, $s$delete from public.carousel_slides$s$, '42501', r || ' no borra carousel_slides');
  end loop;
end $$;

-- 3. Restricciones de datos (como backend/postgres)
do $$
begin
  perform pg_temp.expect_error('postgres', $s$insert into public.leads (full_name, email, consent_accepted) values ('t','t@t.co',false)$s$, '23514', 'lead sin consentimiento rechazado');
  perform pg_temp.expect_error('postgres', $s$insert into public.leads (full_name, consent_accepted) values ('t',true)$s$, '23514', 'lead sin correo ni telefono rechazado');
  perform pg_temp.expect_error('postgres', $s$insert into public.leads (full_name, email, consent_accepted, status) values ('t','t@t.co',true,'otro')$s$, '23514', 'lead con estado invalido rechazado');
  perform pg_temp.expect_error('postgres', $s$insert into public.admin_users (email,password_hash,full_name,role) values ('a@b.co','h','n','admin')$s$, '23514', 'rol invalido rechazado');
  perform pg_temp.expect_error('postgres', $s$insert into public.admin_users (email,password_hash,full_name,role) values ('A@B.co','h','n','owner')$s$, '23514', 'correo en mayusculas rechazado');
  perform pg_temp.expect_error('postgres', $s$insert into public.site_settings (id,company_name,whatsapp_number,whatsapp_default_message,email,city,hero_title,hero_subtitle,data_policy_text) values (2,'x','573000000000','x','x@x.co','x','x','x','x')$s$, '23514', 'site_settings admite solo id = 1');
  perform pg_temp.expect_error('postgres', $s$update public.site_settings set whatsapp_number = '+57 318'$s$, '23514', 'whatsapp con formato invalido rechazado');
  perform pg_temp.expect_error('postgres', $s$insert into public.media_assets (url,storage_path,mime_type,size_bytes,alt_text) values ('u','p','image/png',10,'  ')$s$, '23514', 'media sin alt_text rechazada');
  perform pg_temp.expect_error('postgres', $s$insert into public.media_assets (url,storage_path,mime_type,size_bytes,alt_text) values ('u','p','image/gif',10,'alt')$s$, '23514', 'media con mime no permitido rechazada');
  perform pg_temp.expect_error('postgres', $s$insert into public.services (title,slug,summary) values ('t','Slug Malo','t')$s$, '23514', 'slug invalido rechazado');
  perform pg_temp.expect_error('postgres', $s$insert into public.services (title,slug,summary) values ('t','desarrollo-de-software','t')$s$, '23505', 'slug duplicado rechazado');
  perform pg_temp.expect_error('postgres', $s$insert into public.page_sections (section_key,title) values ('hero','t')$s$, '23505', 'section_key duplicada rechazada');
  perform pg_temp.expect_error('postgres', $s$insert into public.carousel_slides (title, image_url, alt_text) values ('t','https://x.co/a.webp','  ')$s$, '23514', 'diapositiva con imagen sin alt_text rechazada');
  perform pg_temp.expect_error('postgres', $s$insert into public.carousel_slides (title) values ('  ')$s$, '23514', 'diapositiva sin titulo rechazada');
end $$;

-- 4. Un lead valido entra (como backend) y queda con estado y fecha de consentimiento
do $$
declare s text; t timestamptz;
begin
  insert into public.leads (full_name, email, consent_accepted) values ('tmp-lead', 'tmp@example.com', true)
    returning status, consent_timestamp into s, t;
  if s <> 'nuevo' or t is null then raise exception 'FALLO: lead valido sin estado o sin consent_timestamp'; end if;
  raise notice 'OK  lead valido: estado nuevo y consentimiento con fecha';
end $$;

-- 5. Toda tabla del esquema public tiene RLS activo
do $$
declare faltan text;
begin
  select string_agg(tablename, ', ') into faltan from pg_tables where schemaname = 'public' and not rowsecurity;
  if faltan is not null then raise exception 'FALLO: tablas sin RLS: %', faltan; end if;
  raise notice 'OK  todas las tablas de public tienen RLS activo';
end $$;

-- Limpieza
delete from public.leads         where full_name = 'tmp-lead';
delete from public.services      where slug = 'tmp-inactivo';
delete from public.page_sections where section_key = 'tmp_inactiva';
delete from public.carousel_slides where title = 'tmp inactiva';
