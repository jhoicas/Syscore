# syntax=docker/dockerfile:1
# Tres etapas: CSS (Node) -> binario (Rust) -> runtime ligero sin root.

# ---- 1. Tailwind v4: genera static/css/app.css minificado ----
FROM node:22-bookworm-slim AS css
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
# Tailwind escanea templates/ (@source) para conservar solo las clases usadas.
COPY templates ./templates
COPY static/css/input.css ./static/css/input.css
RUN npx tailwindcss -i static/css/input.css -o static/css/app.css --minify

# ---- 2. Binarios Rust (syscore y seed_owner). Misma base Debian que el runtime (glibc) ----
FROM rust:1-bookworm AS build
WORKDIR /app
# Cache de dependencias: primero se compila un esqueleto con solo los manifiestos.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src/bin \
    && echo 'fn main() {}' > src/main.rs \
    && echo 'fn main() {}' > src/bin/seed_owner.rs \
    && cargo build --release --locked \
    && rm -r src target/release/deps/syscore* target/release/syscore target/release/seed_owner
COPY src ./src
COPY templates ./templates
RUN cargo build --release --locked --bin syscore --bin seed_owner

# ---- 3. Runtime ----
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin syscore
WORKDIR /app
COPY --from=build /app/target/release/syscore /app/syscore
COPY --from=build /app/target/release/seed_owner /app/seed_owner
# Las plantillas Askama se compilan dentro del binario; en runtime solo hace falta static/.
COPY static ./static
COPY --from=css /app/static/css/app.css ./static/css/app.css
RUN chown -R syscore:syscore /app
ENV PORT=8080
EXPOSE 8080
USER syscore
CMD ["/app/syscore"]
