-- =============================================================================
-- Supabase Storage: bucket publico `syscore-media`
--
-- Se ejecuta UNA vez en el SQL Editor de Supabase (o con psql contra la base).
-- No va en migrations/ porque el esquema `storage` solo existe en Supabase y
-- sqlx lo aplicaria tambien en una base local de pruebas.
--
-- Modelo:
--   * Lectura: el bucket es publico, asi que las imagenes se sirven por su URL
--     publica (/storage/v1/object/public/syscore-media/...) sin politicas.
--   * Escritura: NO se crea ninguna politica para anon ni authenticated sobre
--     storage.objects. Con RLS activo y sin politicas, solo el backend (clave
--     service_role) puede subir, reemplazar o borrar archivos.
--   * Limites: 5 MiB por archivo y solo imagenes JPEG, PNG, WebP y AVIF.
--     Supabase los aplica en el servidor aunque el cliente lo intente saltar.
-- =============================================================================

insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values (
  'syscore-media',
  'syscore-media',
  true,
  5242880,  -- 5 MiB
  array['image/jpeg', 'image/png', 'image/webp', 'image/avif']
)
on conflict (id) do update
set public             = excluded.public,
    file_size_limit    = excluded.file_size_limit,
    allowed_mime_types = excluded.allowed_mime_types;

-- RLS de storage.objects ya viene activo en Supabase; se reafirma por seguridad.
alter table storage.objects enable row level security;

-- Elimina cualquier politica que alguien haya creado a mano para este bucket
-- (el panel de Supabase ofrece plantillas "permitir a todos subir").
do $$
declare p record;
begin
  for p in
    select policyname
    from pg_policies
    where schemaname = 'storage'
      and tablename  = 'objects'
      and (coalesce(qual, '') ilike '%syscore-media%' or coalesce(with_check, '') ilike '%syscore-media%')
  loop
    execute format('drop policy %I on storage.objects', p.policyname);
    raise notice 'politica eliminada: %', p.policyname;
  end loop;
end
$$;

-- Verificacion: debe devolver 0 filas (ninguna politica abre el bucket)
select policyname, roles, cmd
from pg_policies
where schemaname = 'storage'
  and tablename  = 'objects'
  and (coalesce(qual, '') ilike '%syscore-media%' or coalesce(with_check, '') ilike '%syscore-media%');
