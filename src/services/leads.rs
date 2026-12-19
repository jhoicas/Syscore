//! Validacion de solicitudes de contacto (Ley 1581 de 2012: autorizacion obligatoria).
use serde::Deserialize;

/// Campos del formulario publico (HTMX, `application/x-www-form-urlencoded`).
#[derive(Debug, Default, Deserialize)]
pub struct LeadForm {
    #[serde(default, alias = "full_name")]
    pub name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub service_interest: String,
    #[serde(default)]
    pub message: String,
    /// La casilla llega como "true" (o "on") solo si la persona la marco.
    #[serde(default, alias = "consent_accepted")]
    pub data_consent: String,
    /// Honeypot: campo oculto que una persona real deja vacio.
    #[serde(default)]
    pub website: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct NewLead {
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub service_interest: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LeadError {
    #[error("Debe autorizar el tratamiento de sus datos personales para enviar el formulario.")]
    ConsentRequired,
    #[error("Escriba su nombre.")]
    NameRequired,
    #[error("Indique un correo o un telefono para poder responderle.")]
    ContactRequired,
    #[error("El correo no parece valido.")]
    InvalidEmail,
    #[error("El telefono no parece valido.")]
    InvalidPhone,
    #[error("Alguno de los campos supera la longitud permitida.")]
    TooLong,
    /// Posible bot: se responde como exito sin guardar nada.
    #[error("spam")]
    Spam,
}

fn opt(value: &str) -> Option<String> {
    let v = value.trim();
    (!v.is_empty()).then(|| v.to_string())
}

fn is_consent(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "on" | "1")
}

fn valid_email(email: &str) -> bool {
    let mut parts = email.split('@');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(local), Some(domain), None) => {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !email.chars().any(char::is_whitespace)
        }
        _ => false,
    }
}

fn valid_phone(phone: &str) -> bool {
    let digits = phone.chars().filter(char::is_ascii_digit).count();
    (7..=15).contains(&digits)
        && phone.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '+' | '-' | '(' | ')' | '.'))
}

impl LeadForm {
    /// Las reglas replican los CHECK de `public.leads` para fallar con un mensaje claro antes de la base.
    pub fn validate(&self) -> Result<NewLead, LeadError> {
        if !self.website.trim().is_empty() {
            return Err(LeadError::Spam);
        }
        if !is_consent(&self.data_consent) {
            return Err(LeadError::ConsentRequired);
        }
        let full_name = opt(&self.name).ok_or(LeadError::NameRequired)?;
        let email = opt(&self.email).map(|e| e.to_lowercase());
        let phone = opt(&self.phone);
        if email.is_none() && phone.is_none() {
            return Err(LeadError::ContactRequired);
        }
        if let Some(e) = &email {
            if e.chars().count() > 254 {
                return Err(LeadError::TooLong);
            }
            if !valid_email(e) {
                return Err(LeadError::InvalidEmail);
            }
        }
        if let Some(p) = &phone {
            if p.chars().count() > 32 {
                return Err(LeadError::TooLong);
            }
            if !valid_phone(p) {
                return Err(LeadError::InvalidPhone);
            }
        }
        let service_interest = opt(&self.service_interest);
        let message = opt(&self.message);
        if full_name.chars().count() > 200
            || service_interest.as_ref().is_some_and(|s| s.chars().count() > 200)
            || message.as_ref().is_some_and(|m| m.chars().count() > 4000)
        {
            return Err(LeadError::TooLong);
        }
        Ok(NewLead { full_name, email, phone, service_interest, message })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> LeadForm {
        LeadForm {
            name: "Ana Perez".into(),
            email: "Ana@Empresa.co".into(),
            data_consent: "true".into(),
            ..Default::default()
        }
    }

    #[test]
    fn accepts_valid_form_and_normalizes_email() {
        let lead = form().validate().unwrap();
        assert_eq!(lead.email.as_deref(), Some("ana@empresa.co"));
        assert_eq!(lead.full_name, "Ana Perez");
    }

    #[test]
    fn rejects_without_consent() {
        let mut f = form();
        f.data_consent = String::new();
        assert_eq!(f.validate(), Err(LeadError::ConsentRequired));
        f.data_consent = "false".into();
        assert_eq!(f.validate(), Err(LeadError::ConsentRequired));
    }

    #[test]
    fn accepts_checkbox_on_value() {
        let mut f = form();
        f.data_consent = "on".into();
        assert!(f.validate().is_ok());
    }

    #[test]
    fn requires_email_or_phone() {
        let mut f = form();
        f.email = String::new();
        assert_eq!(f.validate(), Err(LeadError::ContactRequired));
        f.phone = "318 470 5573".into();
        assert!(f.validate().is_ok());
    }

    #[test]
    fn rejects_bad_email_phone_and_name() {
        let mut f = form();
        f.email = "no-es-correo".into();
        assert_eq!(f.validate(), Err(LeadError::InvalidEmail));
        let mut f = form();
        f.email = String::new();
        f.phone = "abc".into();
        assert_eq!(f.validate(), Err(LeadError::InvalidPhone));
        let mut f = form();
        f.name = "   ".into();
        assert_eq!(f.validate(), Err(LeadError::NameRequired));
    }

    #[test]
    fn honeypot_is_flagged_as_spam() {
        let mut f = form();
        f.website = "http://spam.test".into();
        assert_eq!(f.validate(), Err(LeadError::Spam));
    }

    #[test]
    fn rejects_overlong_message() {
        let mut f = form();
        f.message = "x".repeat(4001);
        assert_eq!(f.validate(), Err(LeadError::TooLong));
    }
}
