//! Validacion de imagenes subidas: tamano, tipo declarado y firma real del archivo.
use time::OffsetDateTime;
use uuid::Uuid;

/// Tamano máximo por imagen: 5 MiB (el bucket de Supabase aplica el mismo tope).
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_ALT_CHARS: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Jpeg,
    Png,
    Webp,
    Avif,
}

impl ImageKind {
    pub fn mime(self) -> &'static str {
        match self {
            ImageKind::Jpeg => "image/jpeg",
            ImageKind::Png => "image/png",
            ImageKind::Webp => "image/webp",
            ImageKind::Avif => "image/avif",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ImageKind::Jpeg => "jpg",
            ImageKind::Png => "png",
            ImageKind::Webp => "webp",
            ImageKind::Avif => "avif",
        }
    }

    pub fn from_mime(value: &str) -> Option<ImageKind> {
        match value.trim().to_ascii_lowercase().as_str() {
            "image/jpeg" => Some(ImageKind::Jpeg),
            "image/png" => Some(ImageKind::Png),
            "image/webp" => Some(ImageKind::Webp),
            "image/avif" => Some(ImageKind::Avif),
            _ => None,
        }
    }
}

/// Identifica el formato por los primeros bytes (magic bytes), sin confiar en el nombre ni en el `Content-Type`.
pub fn sniff(bytes: &[u8]) -> Option<ImageKind> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(ImageKind::Jpeg);
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(ImageKind::Png);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(ImageKind::Webp);
    }
    if is_avif(bytes) {
        return Some(ImageKind::Avif);
    }
    None
}

/// AVIF es un contenedor ISO-BMFF: caja `ftyp` con marca `avif`/`avis`, ya sea la
/// marca principal o una de las compatibles.
fn is_avif(bytes: &[u8]) -> bool {
    if bytes.len() < 16 || &bytes[4..8] != b"ftyp" {
        return false;
    }
    let size = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    let end = size.clamp(16, bytes.len());
    let is_brand = |b: &[u8]| b == b"avif" || b == b"avis";
    if is_brand(&bytes[8..12]) {
        return true;
    }
    // Marcas compatibles: despues de la version (bytes 12..16), de 4 en 4.
    bytes[16..end].as_chunks::<4>().0.iter().any(|brand| is_brand(brand))
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum MediaError {
    #[error("El texto alternativo es obligatorio: describa la imagen para quien no puede verla.")]
    MissingAlt,
    #[error("El texto alternativo no puede pasar de 300 caracteres.")]
    AltTooLong,
    #[error("Seleccione un archivo de imagen.")]
    Empty,
    #[error("La imagen supera el máximo de 5 MiB.")]
    TooLarge,
    #[error("Formato no permitido. Use JPEG, PNG, WebP o AVIF.")]
    UnsupportedType,
    #[error("El contenido del archivo no coincide con su tipo declarado.")]
    MimeMismatch,
}

#[derive(Debug)]
pub struct ValidatedImage {
    pub kind: ImageKind,
    pub alt_text: String,
    pub bytes: Vec<u8>,
}

/// Texto alternativo recortado, obligatorio y con tope de longitud.
pub fn validate_alt(alt: &str) -> Result<String, MediaError> {
    let alt = alt.trim();
    if alt.is_empty() {
        return Err(MediaError::MissingAlt);
    }
    if alt.chars().count() > MAX_ALT_CHARS {
        return Err(MediaError::AltTooLong);
    }
    Ok(alt.to_string())
}

/// Valida una subida completa. `declared_mime` es el `Content-Type` de la parte multipart.
pub fn validate_upload(
    declared_mime: Option<&str>,
    bytes: Vec<u8>,
    alt_text: &str,
) -> Result<ValidatedImage, MediaError> {
    let alt_text = validate_alt(alt_text)?;
    if bytes.is_empty() {
        return Err(MediaError::Empty);
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(MediaError::TooLarge);
    }
    let sniffed = sniff(&bytes).ok_or(MediaError::UnsupportedType)?;
    // El tipo declarado debe existir, ser uno permitido y coincidir con el contenido real.
    let declared = declared_mime
        .map(|m| m.split(';').next().unwrap_or("").trim())
        .and_then(ImageKind::from_mime)
        .ok_or(MediaError::UnsupportedType)?;
    if declared != sniffed {
        return Err(MediaError::MimeMismatch);
    }
    Ok(ValidatedImage { kind: sniffed, alt_text, bytes })
}

/// Ruta del objeto en el bucket: `uploads/<anio>/<uuid>.<ext>`. Nunca usa el nombre original.
pub fn storage_path(kind: ImageKind) -> String {
    format!("uploads/{}/{}.{}", OffsetDateTime::now_utc().year(), Uuid::new_v4(), kind.extension())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    const JPG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10, b'J', b'F', b'I', b'F'];

    fn webp() -> Vec<u8> {
        let mut v = b"RIFF".to_vec();
        v.extend_from_slice(&[0x10, 0, 0, 0]);
        v.extend_from_slice(b"WEBPVP8 ");
        v
    }

    fn avif(major: &[u8; 4], compat: &[&[u8; 4]]) -> Vec<u8> {
        let size = 16 + compat.len() * 4;
        let mut v = (size as u32).to_be_bytes().to_vec();
        v.extend_from_slice(b"ftyp");
        v.extend_from_slice(major);
        v.extend_from_slice(&[0, 0, 0, 0]);
        for c in compat {
            v.extend_from_slice(*c);
        }
        v
    }

    #[test]
    fn sniffs_the_four_allowed_formats() {
        assert_eq!(sniff(PNG), Some(ImageKind::Png));
        assert_eq!(sniff(JPG), Some(ImageKind::Jpeg));
        assert_eq!(sniff(&webp()), Some(ImageKind::Webp));
        assert_eq!(sniff(&avif(b"avif", &[])), Some(ImageKind::Avif));
        assert_eq!(sniff(&avif(b"avis", &[])), Some(ImageKind::Avif));
        assert_eq!(sniff(&avif(b"mif1", &[b"miaf", b"avif"])), Some(ImageKind::Avif));
    }

    #[test]
    fn rejects_other_formats_and_garbage() {
        assert_eq!(sniff(b"GIF89a......"), None);
        assert_eq!(sniff(b"<svg xmlns='http://www.w3.org/2000/svg'/>"), None);
        assert_eq!(sniff(b"%PDF-1.7 ......"), None);
        assert_eq!(sniff(&avif(b"heic", &[b"mif1"])), None, "HEIC no es AVIF");
        assert_eq!(sniff(b"RIFF\0\0\0\0WAVE"), None, "RIFF que no es WebP");
        assert_eq!(sniff(&[]), None);
        assert_eq!(sniff(&[0xFF, 0xD8]), None);
    }

    #[test]
    fn accepts_a_matching_upload_and_trims_alt() {
        let ok = validate_upload(Some("image/png"), PNG.to_vec(), "  Rack de servidores  ").unwrap();
        assert_eq!(ok.kind, ImageKind::Png);
        assert_eq!(ok.alt_text, "Rack de servidores");
        let with_params = validate_upload(Some("image/jpeg; charset=binary"), JPG.to_vec(), "x").unwrap();
        assert_eq!(with_params.kind, ImageKind::Jpeg);
    }

    #[test]
    fn alt_text_is_mandatory() {
        for alt in ["", "   ", "\n\t"] {
            assert_eq!(validate_upload(Some("image/png"), PNG.to_vec(), alt).unwrap_err(), MediaError::MissingAlt);
        }
        let long = "a".repeat(MAX_ALT_CHARS + 1);
        assert_eq!(validate_alt(&long), Err(MediaError::AltTooLong));
        assert!(validate_alt(&"a".repeat(MAX_ALT_CHARS)).is_ok());
    }

    #[test]
    fn size_limit_is_5_mib_inclusive() {
        let mut ok = PNG.to_vec();
        ok.resize(MAX_IMAGE_BYTES, 0);
        assert!(validate_upload(Some("image/png"), ok, "x").is_ok());
        let mut big = PNG.to_vec();
        big.resize(MAX_IMAGE_BYTES + 1, 0);
        assert_eq!(validate_upload(Some("image/png"), big, "x").unwrap_err(), MediaError::TooLarge);
        assert_eq!(validate_upload(Some("image/png"), vec![], "x").unwrap_err(), MediaError::Empty);
    }

    #[test]
    fn declared_type_must_match_the_real_content() {
        // Un ejecutable o un HTML con Content-Type de imagen se rechaza por su contenido.
        assert_eq!(
            validate_upload(Some("image/png"), b"<html><script>alert(1)</script></html>".to_vec(), "x").unwrap_err(),
            MediaError::UnsupportedType
        );
        // PNG real declarado como JPEG.
        assert_eq!(validate_upload(Some("image/jpeg"), PNG.to_vec(), "x").unwrap_err(), MediaError::MimeMismatch);
        // Tipo declarado no permitido, aunque el contenido sea una imagen válida.
        assert_eq!(validate_upload(Some("image/gif"), PNG.to_vec(), "x").unwrap_err(), MediaError::UnsupportedType);
        assert_eq!(validate_upload(Some("text/plain"), PNG.to_vec(), "x").unwrap_err(), MediaError::UnsupportedType);
        assert_eq!(validate_upload(None, PNG.to_vec(), "x").unwrap_err(), MediaError::UnsupportedType);
    }

    #[test]
    fn storage_paths_are_unique_and_ignore_user_filenames() {
        let a = storage_path(ImageKind::Webp);
        let b = storage_path(ImageKind::Webp);
        assert_ne!(a, b);
        assert!(a.starts_with("uploads/") && a.ends_with(".webp"));
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-')));
    }
}
