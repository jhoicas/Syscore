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

/// Enlace para abrir el chat de WhatsApp con la persona que dejo su telefono.
/// Celular colombiano de 10 digitos (empieza por 3) se completa con el indicativo 57;
/// un numero de 11 a 15 digitos se toma como ya internacional. Otro formato: sin enlace.
pub fn lead_chat_link(phone: &str, name: &str, company: &str) -> Option<String> {
    let digits: String = phone.chars().filter(char::is_ascii_digit).collect();
    let international = match digits.len() {
        10 if digits.starts_with('3') => format!("57{digits}"),
        11..=15 => digits,
        _ => return None,
    };
    let first_name = name.split_whitespace().next().unwrap_or("");
    let message = format!("Hola {first_name}, le escribimos de {company} por su solicitud de contacto.");
    Some(whatsapp_link(&international, &message))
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

    #[test]
    fn lead_chat_link_completes_colombian_mobiles() {
        let link = lead_chat_link("318 470 5573", "Ana Maria Perez", "SYSCORE S.A.S.").unwrap();
        assert!(link.starts_with("https://wa.me/573184705573?text=Hola%20Ana%2C"), "{link}");
    }

    #[test]
    fn lead_chat_link_keeps_international_and_rejects_unusable_numbers() {
        assert!(lead_chat_link("+57 318 470 5573", "A", "S").unwrap().starts_with("https://wa.me/573184705573?"));
        assert!(lead_chat_link("+1 305 555 0100", "A", "S").unwrap().starts_with("https://wa.me/13055550100?"));
        for bad in ["", "602 555 1234", "12345", "abc"] {
            assert!(lead_chat_link(bad, "A", "S").is_none(), "{bad:?}");
        }
    }
}
