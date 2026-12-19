# Despliegue en producción

Imagen única (`Dockerfile`): Tailwind v4 minificado en una etapa Node, binario Rust `--release` y runtime `debian:bookworm-slim` con `ca-certificates`, usuario no-root (uid 10001). Incluye `syscore` (servidor) y `seed_owner` (primer administrador).

> **Estado de verificación.** `cargo check`, `cargo clippy --all-targets` y `cargo test` (115 pruebas) pasan en local. **El build de Docker no se ha ejecutado** (Docker no está instalado en la máquina de desarrollo): el primer `docker build` es parte del checklist.

## Variables de entorno

Las mismas de `.env.example`. En producción:

| Variable | Valor |
|---|---|
| `DATABASE_URL` | Cadena de conexión de Supabase (pooler o directa) |
| `SUPABASE_URL`, `SUPABASE_SERVICE_ROLE_KEY`, `SUPABASE_BUCKET` | Proyecto, clave de servicio (solo backend) y `syscore-media` |
| `SESSION_SECRET` | `openssl rand -hex 64` (mínimo 64 caracteres) |
| `COOKIE_SECURE` | `true` |
| `CLIENT_IP_HEADER` | `cf-connecting-ip` (solo detrás de Cloudflare) |
| `PUBLIC_BASE_URL` | `https://syscore.co` (sin barra final) |
| `PORT` | `8080` |

`OWNER_EMAIL`, `OWNER_PASSWORD` y `OWNER_FULL_NAME` solo se necesitan el día de ejecutar `seed_owner`; no las dejes guardadas después.

## Prueba local de la imagen

```bash
docker build -t syscore-web .
```

```bash
docker compose up --build
```

Debe responder `http://localhost:8080/healthz`. Para HTTP local pon `COOKIE_SECURE=false` y `CLIENT_IP_HEADER=` vacío en tu `.env`.

## Opción A: Fly.io

Usa `fly.toml` (región `bog`, la más cercana a Cali; cámbiala si no está disponible en tu cuenta).

```bash
fly launch --no-deploy --copy-config --name syscore-web
```

```bash
fly secrets set DATABASE_URL='...' SUPABASE_URL='...' SUPABASE_SERVICE_ROLE_KEY='...' SESSION_SECRET="$(openssl rand -hex 64)"
```

```bash
fly deploy
```

Crear el owner (una sola vez, con las credenciales pasadas solo para ese comando):

```bash
fly ssh console -C "env OWNER_EMAIL=tu@correo OWNER_PASSWORD='...' OWNER_FULL_NAME='Nombre' /app/seed_owner"
```

Dominio: `fly certs add syscore.co` y el DNS en Cloudflare (ver más abajo).

## Opción B: Hetzner + Coolify

1. Servidor Hetzner (CX22 o superior, Ubuntu LTS) e instalación de Coolify según su documentación oficial.
2. En Coolify: **New Resource > Application > repositorio Git**, *Build Pack*: **Dockerfile**, puerto **8080**.
3. Pega las variables de la tabla anterior en **Environment Variables** (marca la clave de servicio y `SESSION_SECRET` como secretas).
4. Dominio `https://syscore.co` en la aplicación; deja que Coolify (Traefik) gestione TLS.
5. **Health check**: ruta `/healthz`, puerto 8080.
6. Crear el owner desde la terminal del contenedor en Coolify: `OWNER_EMAIL=... OWNER_PASSWORD=... OWNER_FULL_NAME=... /app/seed_owner`.
7. Firewall de Hetzner: permite 80/443 **solo desde los rangos de Cloudflare** (https://www.cloudflare.com/ips/). Sin esto, quien llegue directo al origen puede falsificar `cf-connecting-ip` y esquivar el límite de intentos.

## Cloudflare (delante de cualquiera de las dos)

- DNS: registro `A`/`CNAME` de `syscore.co` y `www` hacia el origen, con proxy activado (nube naranja).
- SSL/TLS: modo **Full (strict)**. Activa *Always Use HTTPS*.
- Redirige `www` a la raíz con una *Redirect Rule*.
- No caches `/admin*` ni `/api/*` (regla *Cache Rules*: *Bypass cache*). `/static/*` puede cachearse.
- `CLIENT_IP_HEADER=cf-connecting-ip` ya es el valor por defecto.

## Checklist de lanzamiento

1. **Migraciones en Supabase**: aplicar `migrations/0001_init.sql`, `0002_seed_content.sql` y `0003_carousel_slides.sql` en ese orden; después correr `docs/sql/rls_checks.sql` (todas las pruebas deben pasar). Guía: `docs/supabase-setup.md`.
2. **Bucket `syscore-media`**: ejecutar `docs/sql/storage_bucket.sql` (público para leer, escritura solo con `service_role`).
3. **Secretos** cargados en la plataforma (tabla de variables). Verificar que `.env` no está en git.
4. **Build**: `docker build -t syscore-web .` termina sin errores y la imagen arranca.
5. **`seed_owner`**: crear el primer administrador (ver cada opción). Entrar en `/admin/login`.
6. **Prueba de subida de imagen**: en `/admin`, Biblioteca, subir un JPEG o PNG de menos de 5 MiB con texto alternativo; confirmar que se ve en la URL pública del bucket y asignarla a un servicio o a la portada.
7. **Prueba de cambio de WhatsApp**: en `/admin`, Ajustes, cambiar el número (formato `57` + 10 dígitos), guardar y comprobar que el botón de la portada, el flotante y las páginas de servicio abren `wa.me/<número nuevo>`. Devolver el número real.
8. **Formulario de contacto**: enviar un lead de prueba; casilla de autorización **sin premarcar** (Ley 1581 de 2012) y registro con fecha en `/admin/leads`.
9. **Seguridad**: cabeceras (CSP sin scripts en línea), cookie `HttpOnly; Secure; SameSite=Strict`, y 429 al repetir intentos en `/admin/login`.
10. **SEO**: `/sitemap.xml`, `/robots.txt`, `/llms.txt` con el dominio final y JSON-LD válido (`@id` `https://syscore.co/#organization`).
11. **Responsivo**: revisar portada, un servicio, política y `/admin` en ~390, ~768 y ~1440 px sin desborde horizontal.
12. **Logo real**: copiar el archivo a `static/images/logo-syscore.png` (el wordmark tipográfico se oculta solo cuando la imagen carga).

## Auditoría de contraste (paleta oficial)

Relación de contraste calculada con la fórmula WCAG 2.x:

| Par | Relación | Nivel |
|---|---|---|
| Texto `#F4F4F0` sobre fondo `#051B1E` | 16,1 | AAA |
| Texto `#F4F4F0` sobre superficie `#0A262A` | 14,4 | AAA |
| Texto suave `#9AB0B2` sobre fondo | 7,8 | AAA |
| Texto suave sobre superficie | 7,0 | AAA |
| Acento `#8BC522` sobre fondo (enlaces, estado) | 8,6 | AAA |
| Acento sobre superficie | 7,6 | AAA |
| Botón: `#051B1E` sobre `#8BC522` | 8,6 | AAA |
| Placeholder `#7C9295` sobre fondo | 5,4 | AA |

Pendiente (no verificado): revisión visual en navegador a 390, 768 y 1440 px.
