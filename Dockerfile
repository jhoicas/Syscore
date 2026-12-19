# Esqueleto multi-etapa. Ajustar al primer build real.
FROM node:22-slim AS css
WORKDIR /app
COPY templates ./templates
COPY static ./static
RUN npx --yes @tailwindcss/cli -i static/css/input.css -o static/css/app.css --minify

FROM rust:1-slim AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
COPY templates ./templates
COPY migrations ./migrations
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && apt-get clean
WORKDIR /app
COPY --from=build /app/target/release/syscore /app/syscore
COPY --from=css /app/static ./static
COPY migrations ./migrations
ENV PORT=8080
EXPOSE 8080
USER nobody
CMD ["/app/syscore"]
