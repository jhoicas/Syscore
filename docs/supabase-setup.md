# Puesta en marcha de Supabase y la base de datos

Guía exacta, en orden, para dejar la base de Syscore funcionando. Todo lo de este documento está **validado contra PostgreSQL 17 local** (migraciones, RLS y Storage simulado). Lo que no se pudo verificar sin `cargo` ni Supabase está marcado como **sin verificar**.

## Qué hay en el repositorio

| Archivo | Para qué |
|---|---|
| `migrations/0001_init.sql` | Tablas, restricciones, índices, RLS y privilegios |
| `migrations/0002_seed_content.sql` | Ajustes, 6 servicios y 7 secciones de la portada |
| `migrations/0003_carousel_slides.sql` | Tabla `carousel_slides` (RLS), seccion `carrusel` y 6 diapositivas iniciales |
| `docs/sql/storage_bucket.sql` | Bucket público `syscore-media` (se ejecuta una vez, a mano) |
| `docs/sql/rls_checks.sql` | 44 pruebas de seguridad del esquema |
| `src/bin/seed_owner.rs` | Crea el primer usuario `owner` (**sin verificar**: no compilado) |

## Modelo de seguridad

- El backend Rust usa `DATABASE_URL` (omite RLS) y es la **única** puerta de escritura y de lectura sensible.
- `anon` y `authenticated` solo leen `site_settings`, `services` activos y `page_sections` activas.
- `admin_users`, `leads` y `media_assets`: RLS activo, **sin políticas** y sin privilegios para esos roles.
- `SUPABASE_SERVICE_ROLE_KEY` solo vive en el backend. Nunca en plantillas, JS ni respuestas.
- Storage: bucket público para **leer**; subir, reemplazar y borrar solo con `service_role`.

## Paso 0. Tener `cargo` disponible

`rustup` ya está instalado con la toolchain `stable`, pero Homebrew no la pone en el `PATH`. Verifica:

```bash
cargo --version
```

Si dice `command not found`, agrégalo a tu shell (zsh) y abre una terminal nueva:

```bash
echo 'export PATH="/opt/homebrew/opt/rustup/bin:$PATH"' >> ~/.zshrc
```

Si no hubiera toolchain: `rustup default stable`.

## Paso 1. Crear el proyecto de Supabase y autorizar el acceso

1. Crea el proyecto en el panel de Supabase. Elige la región más cercana a Colombia disponible y guarda la contraseña de la base en tu gestor de contraseñas.
2. Para que Claude pueda operar sobre el proyecto, autoriza el servidor MCP de Supabase con `/mcp` en Claude Code.
3. Reúne estos valores (Panel, sección Project Settings):
   - **URL del proyecto**: `https://<ref>.supabase.co`
   - **service_role key** (Project Settings, API Keys). Es secreta.
   - **Cadena de conexión** (botón Connect). Usa la **directa** (puerto 5432) o el **pooler en modo sesión** (puerto 5432). **No** uses el pooler en modo transacción (puerto 6543): `sqlx` usa sentencias preparadas y falla ahí. Si tu red no tiene IPv6, la conexión directa no responde: usa el pooler en modo sesión.

## Paso 2. Variables de entorno

```bash
cp .env.example .env
```

Edita `.env` (está en `.gitignore`, nunca se sube) y completa `DATABASE_URL`, `SUPABASE_URL`, `SUPABASE_SERVICE_ROLE_KEY`, `SESSION_SECRET`, `OWNER_EMAIL`, `OWNER_PASSWORD` y, si quieres, `OWNER_FULL_NAME`.

- `SESSION_SECRET`: genera 64 bytes aleatorios en hexadecimal:

  ```bash
  openssl rand -hex 64
  ```

- `OWNER_PASSWORD`: mínimo 12 caracteres. El seed rechaza el valor de ejemplo `CHANGE_ME`.

## Paso 3. Aplicar las migraciones

Usa **un solo** camino para no desincronizar el registro de migraciones de `sqlx`.

**Camino recomendado: `sqlx-cli`** (sin verificar: requiere compilar `sqlx-cli`)

```bash
cargo install sqlx-cli --no-default-features --features rustls,postgres
set -a; source .env; set +a
sqlx migrate run
sqlx migrate info
```

`migrate info` debe mostrar `0001`, `0002` y `0003` como aplicadas.

**Alternativa:** cuando `main.rs` llame a `sqlx::migrate!("./migrations")` al arrancar, las migraciones se aplican solas al iniciar el servidor. No mezcles ambos caminos con el editor SQL del panel, porque `sqlx` no reconocería lo que se pegó a mano.

## Paso 4. Crear el bucket de Storage

En el **SQL Editor** de Supabase, pega y ejecuta `docs/sql/storage_bucket.sql`. Es idempotente: se puede repetir.

Debe terminar con la consulta final devolviendo **0 filas** (ninguna política abre el bucket). Resultado: bucket `syscore-media` público, 5 MiB por archivo, solo `image/jpeg`, `image/png`, `image/webp` e `image/avif`. Para cambiar el límite, edita `5242880` (bytes) en el script y vuelve a ejecutarlo.

Comprobación en el panel: Storage, bucket `syscore-media`, debe figurar **Public** y sin políticas propias.

## Paso 5. Crear el usuario `owner`

(sin verificar: requiere compilar)

```bash
cargo run --bin seed_owner
```

Salida esperada: `owner creado: <correo>`. Es idempotente. Para restablecer la contraseña del owner más adelante:

```bash
cargo run --bin seed_owner -- --reset-password
```

El script no imprime contraseña, hash ni URL de conexión. Cuando termines, **borra `OWNER_PASSWORD` de `.env`** o cámbiala: ya quedó guardado solo su hash Argon2id.

## Paso 6. Verificar la seguridad

```bash
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f docs/sql/rls_checks.sql
```

Deben salir 44 líneas `OK` y ningún `FALLO`. Las filas de prueba (`tmp-`) se borran solas.

Comprobación manual desde fuera, con la clave **anon** (Project Settings, API Keys). Debe devolver contenido público y error de permisos en lo privado:

```bash
curl -s "$SUPABASE_URL/rest/v1/services?select=slug&order=sort_order" -H "apikey: <ANON_KEY>"
curl -s "$SUPABASE_URL/rest/v1/leads?select=*" -H "apikey: <ANON_KEY>"
curl -s "$SUPABASE_URL/rest/v1/admin_users?select=*" -H "apikey: <ANON_KEY>"
```

- `services`: 6 filas.
- `leads` y `admin_users`: error `permission denied` (42501). Si devolvieran datos, detente y revisa.

## Endurecimiento recomendado

- **Data API**: como el sitio no consulta Supabase desde el navegador, puedes desactivar la Data API del proyecto (Project Settings, Data API) o dejar expuesto solo el esquema `public`. Así `anon` ni siquiera llega a las tablas.
- **Sesiones**: `tower-sessions-sqlx-store` crea su propia tabla de sesiones (esquema `tower_sessions`, gestionado por la crate). No agregues ese esquema a los esquemas expuestos de la API.
- **Rotación**: si la `service_role key` se filtra, rótala en el panel y actualiza `.env` en el servidor.
- **Respaldo**: activa las copias automáticas del plan de Supabase antes de recibir leads reales.

## Pendientes de confirmar con Syscore

- Dirección física (`site_settings.address` está vacía a propósito: no se inventa).
- Alcance real del soporte "alineado a ISO" (qué norma) y del CCTV (¿incluye monitoreo?).
- Condiciones del alquiler de equipos.
- Texto de autorización de datos (`site_settings.data_policy_text`): revisarlo con asesoría jurídica (Ley 1581 de 2012).
- Redes sociales (`social_links` está vacío).

## Cómo se edita el contenido después

Desde `/admin` (backend, por construir). Convenciones de `page_sections`:

- `cta_url` en `NULL` = el backend arma el enlace `https://wa.me/<whatsapp_number>?text=...` desde `site_settings`.
- `body` admite una lista con un elemento por línea (`cobertura`, `software_pico`).
- Claves actuales: `hero`, `servicios_sitio`, `servicios_codigo`, `cobertura`, `silencio`, `pico_frase`, `software_pico`. Corresponden a los actos de `scrollcraft-work/builds/syscore-home`.
