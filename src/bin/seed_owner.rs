//! Crea el primer usuario `owner` del CMS.
//!
//! Uso (con el entorno ya configurado, ver `.env.example`):
//!
//!     cargo run --bin seed_owner                      # crea el owner si no existe
//!     cargo run --bin seed_owner -- --reset-password  # restablece su contrasena
//!
//! Variables de entorno:
//!     DATABASE_URL      conexion a Postgres (directa o pooler en modo sesion)
//!     OWNER_EMAIL       correo del owner (se guarda en minusculas)
//!     OWNER_PASSWORD    contrasena inicial (minimo 12 caracteres)
//!     OWNER_FULL_NAME   opcional, por defecto "Propietario"
//!
//! Garantias:
//!   * Ninguna credencial vive en el repositorio: todo viene del entorno.
//!   * La contrasena se guarda con Argon2id (parametros por defecto de la crate
//!     `argon2`, sal aleatoria por usuario) en formato PHC.
//!   * Nunca imprime la contrasena, el hash ni la URL de conexion.
//!   * Es idempotente: si el correo ya existe no cambia nada, salvo que se pase
//!     `--reset-password` y el usuario sea owner.

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
    Argon2,
};
use sqlx::postgres::PgPoolOptions;
use std::{env, process::ExitCode};

const MIN_PASSWORD_LEN: usize = 12;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Lee una variable obligatoria y no vacia.
fn required(name: &str) -> Result<String, String> {
    env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("falta la variable de entorno {name}"))
}

async fn run() -> Result<String, Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let reset_password = env::args().any(|arg| arg == "--reset-password");

    let database_url = required("DATABASE_URL")?;
    let email = required("OWNER_EMAIL")?.trim().to_lowercase();
    let password = required("OWNER_PASSWORD")?; // sin trim: los espacios cuentan
    let full_name = env::var("OWNER_FULL_NAME")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Propietario".to_string());

    if !email.contains('@') || email.contains(char::is_whitespace) {
        return Err("OWNER_EMAIL no parece un correo valido".into());
    }
    if password.contains("CHANGE_ME") {
        return Err("OWNER_PASSWORD sigue con el valor de ejemplo; defina una contrasena real".into());
    }
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(format!("OWNER_PASSWORD debe tener al menos {MIN_PASSWORD_LEN} caracteres").into());
    }

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| format!("no se pudo generar el hash de la contrasena: {error}"))?
        .to_string();

    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .map_err(|error| format!("no se pudo conectar a la base de datos: {error}"))?;

    let inserted = sqlx::query(
        "insert into public.admin_users (email, password_hash, full_name, role) \
         values ($1, $2, $3, 'owner') \
         on conflict (email) do nothing",
    )
    .bind(&email)
    .bind(&password_hash)
    .bind(&full_name)
    .execute(&pool)
    .await?
    .rows_affected();

    if inserted == 1 {
        return Ok(format!("owner creado: {email}"));
    }

    if reset_password {
        let updated = sqlx::query(
            "update public.admin_users \
             set password_hash = $1, is_active = true \
             where email = $2 and role = 'owner'",
        )
        .bind(&password_hash)
        .bind(&email)
        .execute(&pool)
        .await?
        .rows_affected();

        return if updated == 1 {
            Ok(format!("contrasena del owner restablecida: {email}"))
        } else {
            Err("ese correo existe pero no es un owner; no se cambio nada".into())
        };
    }

    Ok(format!(
        "ya existe un usuario con el correo {email}; no se cambio nada \
         (use --reset-password para restablecer la contrasena del owner)"
    ))
}
