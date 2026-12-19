//! Enlaces `wa.me` a partir de `site_settings`.

/// Codifica en porcentaje todo byte que no sea "unreserved" (RFC 3986).
fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// `https://wa.me/<numero>?text=<mensaje>`. El numero se reduce a digitos
/// (formato internacional sin "+"); si el mensaje esta vacio no se agrega `text`.
pub fn whatsapp_link(number: &str, message: &str) -> String {
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    let message = message.trim();
    if message.is_empty() {
        format!("https://wa.me/{digits}")
    } else {
        format!("https://wa.me/{digits}?text={}", percent_encode(message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_link_with_encoded_message() {
        assert_eq!(
            whatsapp_link("573184705573", "Hola, quiero información"),
            "https://wa.me/573184705573?text=Hola%2C%20quiero%20informaci%C3%B3n"
        );
    }

    #[test]
    fn strips_non_digits_from_number() {
        assert_eq!(whatsapp_link("+57 318-470 5573", ""), "https://wa.me/573184705573");
    }

    #[test]
    fn encodes_reserved_characters() {
        assert_eq!(whatsapp_link("57300", "a&b=c#d"), "https://wa.me/57300?text=a%26b%3Dc%23d");
    }
}
