//! Cliente WhatsApp Business Cloud API (Meta) — número único de plataforma.
//!
//! Seguridad: la firma del webhook se verifica con HMAC-SHA256 (app secret)
//! en tiempo constante; el token de acceso es de servidor, jamás se expone
//! al cliente ni se escribe en logs. Los comprobantes (imágenes/PDF) se
//! guardan por clave de contenido (sha256) en WHATSAPP_MEDIA_DIR — en
//! producción debe apuntar a un volumen o reemplazarse por R2/S3.

use crate::error::ApiError;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::Duration;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone)]
pub struct WhatsAppConfig {
    pub token: String,
    pub phone_number_id: String,
    pub app_secret: String,
    pub verify_token: String,
    pub graph_version: String,
    pub media_dir: String,
}

impl WhatsAppConfig {
    pub fn from_env() -> Self {
        let env = |k: &str| std::env::var(k).unwrap_or_default().trim().to_string();
        let version = env("WHATSAPP_GRAPH_VERSION");
        Self {
            token: env("WHATSAPP_TOKEN"),
            phone_number_id: env("WHATSAPP_PHONE_NUMBER_ID"),
            app_secret: env("WHATSAPP_APP_SECRET"),
            verify_token: env("WHATSAPP_VERIFY_TOKEN"),
            graph_version: if version.is_empty() { "v23.0".to_string() } else { version },
            media_dir: {
                let d = env("WHATSAPP_MEDIA_DIR");
                if d.is_empty() { "data/whatsapp-media".to_string() } else { d }
            },
        }
    }

    pub fn configurado(&self) -> bool {
        !self.token.is_empty() && !self.phone_number_id.is_empty()
    }

    pub fn webhook_configurado(&self) -> bool {
        !self.app_secret.is_empty() && !self.verify_token.is_empty()
    }

    fn graph_url(&self, path: &str) -> String {
        format!("https://graph.facebook.com/{}/{path}", self.graph_version)
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Verifica la firma `X-Hub-Signature-256` de Meta sobre el cuerpo crudo.
pub fn verify_signature(payload: &[u8], header: &str, secret: &str) -> bool {
    if secret.is_empty() {
        return false;
    }
    let given = header.strip_prefix("sha256=").unwrap_or(header).trim();
    let mut mac = match HmacSha256::new_from_slice(secret.as_bytes()) {
        Ok(m) => m,
        Err(_) => return false,
    };
    mac.update(payload);
    let expected: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    constant_time_eq(expected.as_bytes(), given.as_bytes())
}

/// Normaliza un teléfono a dígitos E.164 sin '+'. Números colombianos de
/// 10 dígitos reciben prefijo 57. Otros países: se respeta lo digitado
/// si ya trae código (11–15 dígitos).
pub fn normalizar_telefono(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 10 && digits.starts_with('3') {
        format!("57{digits}")
    } else {
        digits
    }
}

fn cliente() -> Result<reqwest::Client, ApiError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| ApiError::Internal("WhatsApp: no se pudo crear el cliente HTTP.".into()))
}

/// Envía una plantilla por WhatsApp. Retorna el wamid asignado por Meta.
pub async fn send_template(
    cfg: &WhatsAppConfig,
    telefono: &str,
    plantilla: &str,
    idioma: &str,
    parametros: &[String],
) -> Result<String, ApiError> {
    if !cfg.configurado() {
        return Err(ApiError::Internal(
            "WhatsApp no está configurado en el servidor (faltan WHATSAPP_TOKEN / WHATSAPP_PHONE_NUMBER_ID)."
                .into(),
        ));
    }
    let mut template = serde_json::json!({
        "name": plantilla,
        "language": { "code": idioma },
    });
    if !parametros.is_empty() {
        template["components"] = serde_json::json!([{
            "type": "body",
            "parameters": parametros.iter().map(|p| serde_json::json!({"type":"text","text":p})).collect::<Vec<_>>()
        }]);
    }
    let body = serde_json::json!({
        "messaging_product": "whatsapp",
        "to": telefono,
        "type": "template",
        "template": template,
    });
    let resp = cliente()?
        .post(cfg.graph_url(&format!("{}/messages", cfg.phone_number_id)))
        .bearer_auth(&cfg.token)
        .json(&body)
        .send()
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: error de red al contactar a Meta.".into()))?;
    let status = resp.status();
    let parsed: serde_json::Value = resp
        .json()
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: respuesta inválida de Meta.".into()))?;
    if !status.is_success() {
        let code = parsed["error"]["code"].to_string();
        let msg = parsed["error"]["message"].as_str().unwrap_or("error desconocido");
        return Err(ApiError::Internal(format!(
            "WhatsApp (Meta) respondió {status} código {code}: {msg}"
        )));
    }
    parsed["messages"][0]["id"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| ApiError::Internal("WhatsApp: Meta no devolvió wamid.".into()))
}

/// Descarga un medio recibido (imagen/documento) vía Graph API.
/// Retorna (bytes, mime).
pub async fn download_media(
    cfg: &WhatsAppConfig,
    media_id: &str,
) -> Result<(Vec<u8>, String), ApiError> {
    if !cfg.configurado() {
        return Err(ApiError::Internal("WhatsApp no está configurado en el servidor.".into()));
    }
    let client = cliente()?;
    let meta: serde_json::Value = client
        .get(cfg.graph_url(media_id))
        .bearer_auth(&cfg.token)
        .send()
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: error de red consultando el medio.".into()))?
        .json()
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: metadatos de medio inválidos.".into()))?;
    let url = meta["url"]
        .as_str()
        .ok_or_else(|| ApiError::Internal("WhatsApp: el medio no trajo URL de descarga.".into()))?
        .to_string();
    let mime = meta["mime_type"]
        .as_str()
        .unwrap_or("application/octet-stream")
        .to_string();
    let resp = client
        .get(&url)
        .bearer_auth(&cfg.token)
        .send()
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: error de red descargando el medio.".into()))?;
    if !resp.status().is_success() {
        return Err(ApiError::Internal(format!(
            "WhatsApp: la descarga del medio respondió {}",
            resp.status()
        )));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: no se pudieron leer los bytes del medio.".into()))?
        .to_vec();
    Ok((bytes, mime))
}

fn extension_para(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "application/pdf" => "pdf",
        _ => "bin",
    }
}

/// Guarda el medio por clave de contenido (sha256). Retorna (storage_key, sha256_hex).
pub async fn guardar_media(
    cfg: &WhatsAppConfig,
    bytes: &[u8],
    mime: &str,
) -> Result<(String, String), ApiError> {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let sha: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let key = format!("{}.{}", sha, extension_para(mime));
    let dir = PathBuf::from(&cfg.media_dir);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: no se pudo crear el directorio de medios.".into()))?;
    tokio::fs::write(dir.join(&key), bytes)
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: no se pudo guardar el medio.".into()))?;
    Ok((key, sha))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn firma(payload: &[u8], secret: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac");
        mac.update(payload);
        format!(
            "sha256={}",
            mac.finalize()
                .into_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        )
    }

    #[test]
    fn verifica_firma_valida_e_invalida() {
        let payload = br#"{"entry":[]}"#;
        let sig = firma(payload, "secreto-de-prueba");
        assert!(verify_signature(payload, &sig, "secreto-de-prueba"));
        assert!(!verify_signature(payload, &sig, "otro-secreto"));
        assert!(!verify_signature(b"{}", &sig, "secreto-de-prueba"));
        assert!(!verify_signature(payload, &sig, ""));
    }

    #[test]
    fn normaliza_telefono_colombiano() {
        assert_eq!(normalizar_telefono("300 123 4567"), "573001234567");
        assert_eq!(normalizar_telefono("+57 (300) 123-4567"), "573001234567");
        assert_eq!(normalizar_telefono("573001234567"), "573001234567");
    }
}
