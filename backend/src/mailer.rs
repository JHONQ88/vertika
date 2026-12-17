use reqwest::Client;
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailProvider {
    Webhook,
    Brevo,
    Resend,
    None,
}

#[derive(Debug, Clone)]
pub struct EmailConfig {
    pub provider: EmailProvider,
    pub api_key: String,
    pub webhook_url: String,
    pub from_email: String,
    pub from_name: String,
    pub using_default_from: bool,
    pub reply_to: Option<String>,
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
        ("Vértika".to_string(), "soporte@mail.vertikaph.com".to_string())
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
    #[allow(clippy::too_many_arguments)]
    pub fn from_values(
        webhook_url: Option<String>,
        webhook_secret: Option<String>,
        brevo_key: Option<String>,
        resend_key: Option<String>,
        email_from: Option<String>,
        brevo_from: Option<String>,
        resend_from: Option<String>,
        default_from: &str,
    ) -> Self {
        let webhook_url = webhook_url
            .map(|s| s.trim().to_string())
            .filter(|s| s.starts_with("https://") || s.starts_with("http://"));
        let webhook_secret = webhook_secret
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let brevo_key = brevo_key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let resend_key = resend_key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let email_from = email_from.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let brevo_from = brevo_from.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let resend_from = resend_from.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

        if let Some(url) = webhook_url {
            let (default_name, _) = parse_from_header(default_from);
            let (from_name, from_email) = if let Some(raw) = email_from {
                parse_from_header(&raw)
            } else {
                (default_name, "Cuenta Gmail (Apps Script)".to_string())
            };
            return Self {
                provider: EmailProvider::Webhook,
                api_key: webhook_secret.unwrap_or_default(),
                webhook_url: url,
                from_email,
                from_name,
                using_default_from: false,
                reply_to: None,
            };
        }

        let (provider, api_key, chosen_from) = if let Some(key) = brevo_key {
            let from_raw = email_from
                .clone()
                .or(brevo_from.clone())
                .or(resend_from.clone());
            (EmailProvider::Brevo, key, from_raw)
        } else if let Some(key) = resend_key {
            let from_raw = resend_from.clone().or(email_from.clone());
            (EmailProvider::Resend, key, from_raw)
        } else {
            let from_raw = email_from.or(resend_from).or(brevo_from);
            (EmailProvider::None, String::new(), from_raw)
        };

        let using_default_from = chosen_from.is_none();
        let raw_from = chosen_from.unwrap_or_else(|| default_from.trim().to_string());
        let (from_name, from_email) = parse_from_header(&raw_from);

        Self {
            provider,
            api_key,
            webhook_url: String::new(),
            from_email,
            from_name,
            using_default_from,
            reply_to: None,
        }
    }

    pub fn with_reply_to(mut self, reply_to: Option<String>) -> Self {
        self.reply_to = reply_to
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self
    }

    pub fn from_env(default_from: &str) -> Self {
        Self::from_values(
            non_empty_env("EMAIL_WEBHOOK_URL"),
            non_empty_env("EMAIL_WEBHOOK_SECRET"),
            non_empty_env("BREVO_API_KEY"),
            non_empty_env("RESEND_API_KEY"),
            non_empty_env("EMAIL_FROM"),
            non_empty_env("BREVO_FROM_EMAIL"),
            non_empty_env("RESEND_FROM_EMAIL"),
            default_from,
        )
        .with_reply_to(non_empty_env("EMAIL_REPLY_TO"))
    }

    pub fn is_configured(&self) -> bool {
        match self.provider {
            EmailProvider::Webhook => !self.webhook_url.is_empty(),
            EmailProvider::Brevo | EmailProvider::Resend => !self.api_key.is_empty(),
            EmailProvider::None => false,
        }
    }

    pub fn mode_label(&self) -> &'static str {
        match self.provider {
            EmailProvider::Webhook => "GMAIL_WEBHOOK",
            EmailProvider::Brevo => "BREVO",
            EmailProvider::Resend => "RESEND",
            EmailProvider::None => "SIMULADO",
        }
    }

    pub fn formatted_from(&self) -> String {
        if self.provider == EmailProvider::Webhook {
            return format!("{} ({})", self.from_name.trim(), self.from_email.trim());
        }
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
        EmailProvider::Webhook => {
            let resp = client
                .post(&cfg.webhook_url)
                .json(&json!({
                    "secret": cfg.api_key,
                    "to": to_email,
                    "subject": subject,
                    "html": html,
                    "fromName": cfg.from_name,
                }))
                .send()
                .await
                .map_err(|e| e.to_string().chars().take(220).collect::<String>())?;

            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            if !status.is_success() {
                return Err(format!(
                    "Webhook correo HTTP {status}: {}",
                    text.chars().take(220).collect::<String>()
                ));
            }
            let trimmed = text.trim();
            if trimmed.starts_with('<') {
                return Err(
                    "Google Apps Script devolvió HTML en lugar de JSON. Verifica que la implementación sea 'Aplicación web' con acceso 'Cualquier persona'.".into(),
                );
            }
            if trimmed.is_empty() {
                return Ok(None);
            }
            let body: Value = serde_json::from_str(trimmed).unwrap_or_else(|_| json!({}));
            if body.get("ok").and_then(|v| v.as_bool()) == Some(false) {
                let err_msg = body
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("error rechazado por el script");
                return Err(format!("Gmail Webhook: {err_msg}"));
            }
            Ok(body.get("id").and_then(|v| v.as_str()).map(str::to_string))
        }
        EmailProvider::Brevo => {
            let mut payload = json!({
                "sender": {
                    "name": cfg.from_name,
                    "email": cfg.from_email,
                },
                "to": [{ "email": to_email }],
                "subject": subject,
                "htmlContent": html,
            });
            if let Some(rt) = cfg.reply_to.as_deref().filter(|s| !s.is_empty()) {
                payload["replyTo"] = json!({ "email": rt });
            }
            let resp = client
                .post("https://api.brevo.com/v3/smtp/email")
                .header("api-key", &cfg.api_key)
                .json(&payload)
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
            let mut payload = json!({
                "from": cfg.formatted_from(),
                "to": [to_email],
                "subject": subject,
                "html": html,
            });
            if let Some(rt) = cfg.reply_to.as_deref().filter(|s| !s.is_empty()) {
                payload["reply_to"] = json!(rt);
            }
            let resp = client
                .post("https://api.resend.com/emails")
                .bearer_auth(&cfg.api_key)
                .json(&payload)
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
            "No hay proveedor de correo configurado en el servidor (define EMAIL_WEBHOOK_URL, BREVO_API_KEY o RESEND_API_KEY).".into(),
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
    fn email_config_prioritizes_webhook_then_brevo_then_fallback() {
        let webhook = EmailConfig::from_values(
            Some("https://script.google.com/macros/s/abc/exec".into()),
            Some("sec-123".into()),
            Some("xkeysib-test".into()),
            None,
            None,
            None,
            None,
            "Vértika <soporte@vertika.co>",
        );
        assert_eq!(webhook.provider, EmailProvider::Webhook);
        assert_eq!(webhook.mode_label(), "GMAIL_WEBHOOK");
        assert!(webhook.is_configured());
        assert!(!webhook.using_default_from);
        assert_eq!(webhook.api_key, "sec-123");

        let brevo = EmailConfig::from_values(
            None,
            None,
            Some("xkeysib-test".into()),
            Some("re_test".into()),
            Some("Notificaciones Vértika <no-reply@gmail.com>".into()),
            None,
            None,
            "Vértika <soporte@vertika.co>",
        );
        assert_eq!(brevo.provider, EmailProvider::Brevo);
        assert_eq!(brevo.mode_label(), "BREVO");
        assert!(!brevo.using_default_from);
        assert_eq!(
            brevo.formatted_from(),
            "Notificaciones Vértika <no-reply@gmail.com>"
        );

        let fallback = EmailConfig::from_values(
            None,
            None,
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

    #[test]
    fn with_reply_to_and_empty_fallback_use_verified_domain() {
        assert_eq!(
            parse_from_header(""),
            ("Vértika".into(), "soporte@mail.vertikaph.com".into())
        );
        let cfg = EmailConfig::from_values(
            None,
            None,
            None,
            Some("re_test".into()),
            None,
            None,
            None,
            "Vértika <soporte@mail.vertikaph.com>",
        )
        .with_reply_to(Some("  soporte@vertikaph.com  ".into()));
        assert_eq!(cfg.reply_to.as_deref(), Some("soporte@vertikaph.com"));
        let empty_rt = cfg.with_reply_to(Some("   ".into()));
        assert_eq!(empty_rt.reply_to, None);
    }
}
