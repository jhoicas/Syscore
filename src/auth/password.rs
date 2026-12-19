//! Hash y verificacion de contrasenas con Argon2id (formato PHC, sal aleatoria).
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use std::sync::OnceLock;

fn argon2() -> Argon2<'static> {
    // Argon2id con los parametros por defecto de la crate (los mismos de `seed_owner`).
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
}

pub fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(argon2().hash_password(password.as_bytes(), &salt)?.to_string())
}

/// `true` solo si la contrasena coincide. Un hash mal formado cuenta como no coincidencia.
pub fn verify_password(password: &str, phc_hash: &str) -> bool {
    match PasswordHash::new(phc_hash) {
        Ok(parsed) => argon2().verify_password(password.as_bytes(), &parsed).is_ok(),
        Err(_) => false,
    }
}

/// Hash descartable para gastar el mismo tiempo cuando el correo no existe,
/// de modo que la respuesta no revele (por latencia) si la cuenta existe.
pub fn dummy_hash() -> &'static str {
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| hash_password("contrasena-descartable-sin-uso").expect("argon2 disponible"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_argon2id_phc_and_verifies() {
        let hash = hash_password("una-contrasena-larga-123").unwrap();
        assert!(hash.starts_with("$argon2id$"), "debe ser Argon2id: {hash}");
        assert!(verify_password("una-contrasena-larga-123", &hash));
        assert!(!verify_password("otra-contrasena", &hash));
    }

    #[test]
    fn salts_are_unique_per_hash() {
        assert_ne!(hash_password("misma").unwrap(), hash_password("misma").unwrap());
    }

    #[test]
    fn malformed_hash_never_verifies() {
        assert!(!verify_password("x", "no-es-un-hash"));
        assert!(!verify_password("x", ""));
    }

    #[test]
    fn dummy_hash_is_valid_and_never_matches_real_input() {
        assert!(dummy_hash().starts_with("$argon2id$"));
        assert!(!verify_password("cualquiera", dummy_hash()));
    }
}
