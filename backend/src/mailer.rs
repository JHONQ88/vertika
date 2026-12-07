use reqwest::Client;
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailProvider {
    Brevo,
    Resend,
    None,
}

#[derive(Debug, Clone)]
pub struct EmailConfig {
    pub provider: EmailProvider,
    pub api_key: String,
    pub from_email: String,
    pub from_name: String,
    pub using_default_from: bool,
}

pub fn parse_from_header(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if let (Some(lt), Some(gt)) = (trimmed.find('<'), trimmed.rfind('>')) {
        if gt > lt {
            let name = trimmed[..lt].trim().trim_matches('"').trim();
            let email = trimmed[lt + 1..gt].trim();
            if !email.is_empty() {
                return (
                    if name.is_empty() {
                        "Vértika".to_string()
                    } else {
                        name.to_string()
                    },
                    email.to_string(),
                );
            }
        }
    }
    if trimmed.is_empty() {
        ("Vértika".to_string(), "soporte@vertika.co".to_string())
    } else {
        ("Vértika".to_string(), trimmed.to_string())
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

impl EmailConfig {
    pub fn from_values(
        brevo_key: Option<String>,
        resend_key: Option<String>,
        email_from: Option<String>,
        brevo_from: Option<String>,
        resend_from: Option<String>,
        default_from: &str,
    ) -> Self {
        let brevo_key = brevo_key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let resend_key = resend_key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let email_from = email_from.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let brevo_from = brevo_from.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let resend_from = resend_from.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

        let (provider, api_key, chosen_from) = if let Some(key) = brevo_key {
            let from_raw = email_from
                .clone()
                .or(brevo_from.clone())
                .or(resend_from.clone());
            (EmailProvider::Brevo, key, from_raw)
        } else if let Some(key) = resend_key {
            let from_raw = resend_from
                .clone()
                .or(email_from.clone());
            (EmailProvider::Resend, key, from_raw)
        } else {
            let from_raw = email_from
                .or(resend_from)
                .or(brevo_from);
            (EmailProvider::None, String::new(), from_raw)
        };

        let using_default_from = chosen_from.is_none();
        let raw_from = chosen_from.unwrap_or_else(|| default_from.trim().to_string());
        let (from_name, from_email) = parse_from_header(&raw_from);

        Self {
            provider,
            api_key,
            from_email,
            from_name,
            using_default_from,
        }
    }

    pub fn from_env(default_from: &str) -> Self {
        Self::from_values(
            non_empty_env("BREVO_API_KEY"),
            non_empty_env("RESEND_API_KEY"),
            non_empty_env("EMAIL_FROM"),
            non_empty_env("BREVO_FROM_EMAIL"),
            non_empty_env("RESEND_FROM_EMAIL"),
            default_from,
        )
    }

    pub fn is_configured(&self) -> bool {
        self.provider != EmailProvider::None && !self.api_key.is_empty()
    }

    pub fn mode_label(&self) -> &'static str {
        match self.provider {
            EmailProvider::Brevo => "BREVO",
            EmailProvider::Resend => "RESEND",
            EmailProvider::None => "SIMULADO",
        }
    }

    pub fn formatted_from(&self) -> String {
        if self.from_name.trim().is_empty() {
            self.from_email.clone()
        } else {
            format!("{} <{}>", self.from_name.trim(), self.from_email.trim())
        }
    }
}

pub async fn send_email(
    client: &Client,
    cfg: &EmailConfig,
    to_email: &str,
    subject: &str,
    html: &str,
) -> Result<Option<String>, String> {
    match cfg.provider {
        EmailProvider::Brevo => {
            let resp = client
                .post("https://api.brevo.com/v3/smtp/email")
                .header("api-key", &cfg.api_key)
                .json(&json!({
                    "sender": {
                        "name": cfg.from_name,
                        "email": cfg.from_email,
                    },
                    "to": [{ "email": to_email }],
                    "subject": subject,
                    "htmlContent": html,
                }))
                .send()
                .await
                .map_err(|e| e.to_string().chars().take(220).collect::<String>())?;

            if resp.status().is_success() {
                let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
                Ok(body
                    .get("messageId")
                    .and_then(|v| v.as_str())
                    .map(str::to_string))
            } else {
                let status = resp.status();
                let err_txt = resp.text().await.unwrap_or_default();
                Err(format!(
                    "Brevo HTTP {status}: {}",
                    err_txt.chars().take(220).collect::<String>()
                ))
            }
        }
        EmailProvider::Resend => {
            let resp = client
                .post("https://api.resend.com/emails")
                .bearer_auth(&cfg.api_key)
                .json(&json!({
                    "from": cfg.formatted_from(),
                    "to": [to_email],
                    "subject": subject,
                    "html": html,
                }))
                .send()
                .await
                .map_err(|e| e.to_string().chars().take(220).collect::<String>())?;

            if resp.status().is_success() {
                let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
                Ok(body.get("id").and_then(|v| v.as_str()).map(str::to_string))
            } else {
                let status = resp.status();
                let err_txt = resp.text().await.unwrap_or_default();
                Err(format!(
                    "Resend HTTP {status}: {}",
                    err_txt.chars().take(220).collect::<String>()
                ))
            }
        }
        EmailProvider::None => Err(
            "No hay proveedor de correo configurado en el servidor (define BREVO_API_KEY o RESEND_API_KEY y EMAIL_FROM).".into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_from_header_handles_named_and_bare_addresses() {
        assert_eq!(
            parse_from_header("Vértika Soporte <soporte@vertika.co>"),
            ("Vértika Soporte".into(), "soporte@vertika.co".into())
        );
        assert_eq!(
            parse_from_header("admin@conjunto.com"),
            ("Vértika".into(), "admin@conjunto.com".into())
        );
    }

    #[test]
    fn email_config_prefers_brevo_and_formats_from() {
        let cfg = EmailConfig::from_values(
            Some("xkeysib-test".into()),
            Some("re_test".into()),
            Some("Notificaciones Vértika <no-reply@gmail.com>".into()),
            None,
            None,
            "Vértika <soporte@vertika.co>",
        );
        assert_eq!(cfg.provider, EmailProvider::Brevo);
        assert_eq!(cfg.mode_label(), "BREVO");
        assert!(!cfg.using_default_from);
        assert_eq!(
            cfg.formatted_from(),
            "Notificaciones Vértika <no-reply@gmail.com>"
        );

        let fallback = EmailConfig::from_values(
            None,
            None,
            None,
            None,
            None,
            "Vértika Cobros <cobros@vertika.co>",
        );
        assert_eq!(fallback.provider, EmailProvider::None);
        assert!(!fallback.is_configured());
        assert!(fallback.using_default_from);
        assert_eq!(fallback.mode_label(), "SIMULADO");
        assert_eq!(fallback.from_email, "cobros@vertika.co");
    }
}
