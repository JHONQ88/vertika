//! Cliente WhatsApp Business Cloud API (Meta) — número único de plataforma.
//!
//! Seguridad: la firma del webhook se verifica con HMAC-SHA256 (app secret)
//! en tiempo constante; el token de acceso es de servidor, jamás se expone
//! al cliente ni se escribe en logs. Los comprobantes (imágenes/PDF) se
//! guardan por clave de contenido (sha256) en Cloudflare R2 (bucket privado
//! vía S3 SigV4) cuando R2_* está configurado; sin R2 se usa el directorio
//! local WHATSAPP_MEDIA_DIR (solo desarrollo/pruebas).

use crate::error::ApiError;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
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
    pub r2_endpoint: String,
    pub r2_bucket: String,
    pub r2_access_key: String,
    pub r2_secret_key: String,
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
            r2_endpoint: env("R2_ENDPOINT").trim_end_matches('/').to_string(),
            r2_bucket: env("R2_BUCKET"),
            r2_access_key: env("R2_ACCESS_KEY_ID"),
            r2_secret_key: env("R2_SECRET_ACCESS_KEY"),
        }
    }

    pub fn r2_configurado(&self) -> bool {
        !self.r2_endpoint.is_empty()
            && !self.r2_bucket.is_empty()
            && !self.r2_access_key.is_empty()
            && !self.r2_secret_key.is_empty()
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

/// Mención de unidad extraída del texto del residente (caption o mensaje del
/// chat). La referencia bancaria casi nadie la escribe; torre+apto sí llegan.
#[derive(Debug, Clone, PartialEq)]
pub struct UnidadMencion {
    pub torre: Option<String>,
    pub numero: String,
}

fn token_es_numero(tok: &str) -> bool {
    !tok.is_empty() && tok.chars().all(|c| c.is_ascii_digit())
}

/// Busca «TORRE 4 … APTO 1204», «T4-1204», «apto 707 torre 2», etc.
pub fn extraer_unidad_de_texto(texto: &str) -> Option<UnidadMencion> {
    let tokens: Vec<String> = texto
        .to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    let siguiente_numero = |desde: usize| -> Option<String> {
        tokens[desde..]
            .iter()
            .find(|t| token_es_numero(t))
            .cloned()
    };
    let mut torre: Option<String> = None;
    let mut torre_idx: Option<usize> = None;
    let mut numero: Option<String> = None;
    for (i, tok) in tokens.iter().enumerate() {
        if tok == "TORRE" && torre.is_none() {
            if let Some(next) = tokens.get(i + 1) {
                if token_es_numero(next) {
                    torre = Some(next.clone());
                    torre_idx = Some(i + 1);
                } else if next.len() == 1 && next.chars().all(|c| c.is_ascii_alphabetic()) {
                    torre = Some(next.clone());
                    torre_idx = Some(i + 1);
                }
            }
        }
        if (tok == "APTO" || tok == "APT" || tok == "APARTAMENTO") && numero.is_none() {
            numero = siguiente_numero(i + 1);
        }
    }
    // «Torre 4 1204» sin la palabra apto: el número siguiente a la torre es el apto.
    if numero.is_none() {
        if let Some(ti) = torre_idx {
            numero = tokens[ti + 1..]
                .iter()
                .find(|t| token_es_numero(t))
                .cloned();
        }
    }
    if torre.is_none() {
        for tok in &tokens {
            if tok.len() >= 2
                && tok.starts_with('T')
                && tok[1..].chars().all(|c| c.is_ascii_digit())
            {
                torre = Some(tok[1..].to_string());
                break;
            }
        }
    }
    if numero.is_none() {
        for (i, tok) in tokens.iter().enumerate() {
            // T4 + siguiente token numérico (T4-1204, T4 1204)
            if tok.len() >= 2
                && tok.starts_with('T')
                && tok[1..].chars().all(|c| c.is_ascii_digit())
            {
                if let Some(next) = tokens.get(i + 1) {
                    if token_es_numero(next) {
                        if torre.is_none() {
                            torre = Some(tok[1..].to_string());
                        }
                        numero = Some(next.clone());
                        break;
                    }
                }
            }
            // T4APTO1204 en un solo token
            if let Some(rest) = tok.strip_prefix('T') {
                let digitos_torre: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if !digitos_torre.is_empty() && digitos_torre.len() < rest.len() {
                    let resto = &rest[digitos_torre.len()..];
                    let resto = resto.strip_prefix("APTO").unwrap_or(resto);
                    if token_es_numero(resto) {
                        if torre.is_none() {
                            torre = Some(digitos_torre);
                        }
                        numero = Some(resto.to_string());
                        break;
                    }
                }
            }
        }
    }
    numero.map(|n| UnidadMencion { torre, numero: n })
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
    nombres_parametros: Option<&[String]>,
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
        // Plantillas creadas con variables nombradas ({{nombre_residente}}, …)
        // exigen parameter_name en cada parámetro; si no vienen nombres se
        // mantiene el formato posicional clásico.
        let params: Vec<serde_json::Value> = parametros
            .iter()
            .enumerate()
            .map(|(i, p)| match nombres_parametros.and_then(|n| n.get(i)) {
                Some(name) if !name.trim().is_empty() => {
                    serde_json::json!({"type":"text","parameter_name":name,"text":p})
                }
                _ => serde_json::json!({"type":"text","text":p}),
            })
            .collect();
        template["components"] = serde_json::json!([{
            "type": "body",
            "parameters": params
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
        let subcode = parsed["error"]["error_subcode"].to_string();
        let msg = parsed["error"]["message"].as_str().unwrap_or("error desconocido");
        let detail = parsed["error"]["error_data"]["details"]
            .as_str()
            .unwrap_or("");
        let detalle = if detail.is_empty() {
            String::new()
        } else {
            format!(" · detalle: {detail}")
        };
        return Err(ApiError::Internal(format!(
            "WhatsApp (Meta) respondió {status} código {code} subcódigo {subcode}: {msg}{detalle}"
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

fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex_bytes(&hasher.finalize())
}

fn hmac_bytes(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("hmac key");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// Firma SigV4 (S3/R2). `headers` debe ir en minúsculas y ordenado (BTreeMap).
#[allow(clippy::too_many_arguments)]
fn sigv4_authorization(
    method: &str,
    canonical_uri: &str,
    canonical_query: &str,
    headers: &BTreeMap<String, String>,
    payload_hash: &str,
    access_key: &str,
    secret_key: &str,
    region: &str,
    service: &str,
    date8: &str,
    amz_date: &str,
) -> String {
    let canonical_headers: String = headers
        .iter()
        .map(|(k, v)| format!("{}:{}\n", k, v.trim()))
        .collect();
    let signed_headers: Vec<&String> = headers.keys().collect();
    let signed_headers_str = signed_headers
        .iter()
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let canonical_request = format!(
        "{method}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\n{signed_headers_str}\n{payload_hash}"
    );
    let scope = format!("{date8}/{region}/{service}/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let k_date = hmac_bytes(format!("AWS4{secret_key}").as_bytes(), date8.as_bytes());
    let k_region = hmac_bytes(&k_date, region.as_bytes());
    let k_service = hmac_bytes(&k_region, service.as_bytes());
    let k_signing = hmac_bytes(&k_service, b"aws4_request");
    let signature = hex_bytes(&hmac_bytes(&k_signing, string_to_sign.as_bytes()));
    format!(
        "AWS4-HMAC-SHA256 Credential={access_key}/{scope}, SignedHeaders={signed_headers_str}, Signature={signature}"
    )
}

fn r2_host(endpoint: &str) -> String {
    let e = endpoint.trim_end_matches('/');
    let e = e.strip_prefix("https://").unwrap_or(e);
    let e = e.strip_prefix("http://").unwrap_or(e);
    e.split('/').next().unwrap_or(e).to_string()
}

/// Ejecuta PUT/GET firmado contra R2. Retorna (status, bytes de respuesta).
async fn r2_execute(
    cfg: &WhatsAppConfig,
    method: &str,
    key: &str,
    body: Option<&[u8]>,
    content_type: Option<&str>,
) -> Result<(u16, Vec<u8>), ApiError> {
    let payload: &[u8] = body.unwrap_or(&[]);
    let payload_hash = sha256_hex(payload);
    let now = chrono::Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date8 = amz_date[..8].to_string();
    let host = r2_host(&cfg.r2_endpoint);
    let canonical_uri = format!("/{}/{}", cfg.r2_bucket, key);
    let mut headers = BTreeMap::new();
    if let Some(ct) = content_type {
        headers.insert("content-type".to_string(), ct.to_string());
    }
    headers.insert("host".to_string(), host.clone());
    headers.insert("x-amz-content-sha256".to_string(), payload_hash.clone());
    headers.insert("x-amz-date".to_string(), amz_date.clone());
    let auth = sigv4_authorization(
        method,
        &canonical_uri,
        "",
        &headers,
        &payload_hash,
        &cfg.r2_access_key,
        &cfg.r2_secret_key,
        "auto",
        "s3",
        &date8,
        &amz_date,
    );
    let url = format!("{}{}", cfg.r2_endpoint.trim_end_matches('/'), canonical_uri);
    let mut req = cliente()?
        .request(reqwest::Method::from_bytes(method.as_bytes()).unwrap(), &url)
        .header("Authorization", auth)
        .header("x-amz-content-sha256", &payload_hash)
        .header("x-amz-date", &amz_date);
    if let Some(ct) = content_type {
        req = req.header("Content-Type", ct);
    }
    if body.is_some() {
        req = req.body(payload.to_vec());
    }
    let resp = req
        .send()
        .await
        .map_err(|_| ApiError::Internal("Almacenamiento: error de red con R2.".into()))?;
    let status = resp.status().as_u16();
    let bytes = resp
        .bytes()
        .await
        .map_err(|_| ApiError::Internal("Almacenamiento: respuesta inválida de R2.".into()))?
        .to_vec();
    Ok((status, bytes))
}

fn mime_para_extension(ext: &str) -> &'static str {
    match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// Guarda el medio por clave de contenido (sha256). Retorna (storage_key, sha256_hex).
/// Con R2 configurado escribe en el bucket privado; si falla, cae a disco local
/// para no perder el comprobante (queda advertencia en logs).
pub async fn guardar_media(
    cfg: &WhatsAppConfig,
    bytes: &[u8],
    mime: &str,
) -> Result<(String, String), ApiError> {
    let sha = sha256_hex(bytes);
    let key = format!("{}.{}", sha, extension_para(mime));
    if cfg.r2_configurado() {
        match r2_execute(cfg, "PUT", &key, Some(bytes), Some(mime)).await {
            Ok((status, _)) if (200..300).contains(&status) => return Ok((key, sha)),
            Ok((status, _)) => {
                tracing::warn!("WhatsApp: R2 respondió {status} al guardar {key}; se usa disco local");
            }
            Err(e) => {
                tracing::warn!("WhatsApp: error de R2 al guardar {key}: {e:?}; se usa disco local");
            }
        }
    }
    let dir = PathBuf::from(&cfg.media_dir);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: no se pudo crear el directorio de medios.".into()))?;
    tokio::fs::write(dir.join(&key), bytes)
        .await
        .map_err(|_| ApiError::Internal("WhatsApp: no se pudo guardar el medio.".into()))?;
    Ok((key, sha))
}

/// Lee un medio guardado (R2 primero, disco local como respaldo).
/// Retorna (bytes, mime).
pub async fn leer_media(
    cfg: &WhatsAppConfig,
    storage_key: &str,
) -> Result<(Vec<u8>, String), ApiError> {
    let ext = storage_key.rsplit('.').next().unwrap_or("");
    let mime = mime_para_extension(ext).to_string();
    if cfg.r2_configurado() {
        match r2_execute(cfg, "GET", storage_key, None, None).await {
            Ok((status, bytes)) if (200..300).contains(&status) => return Ok((bytes, mime)),
            Ok((status, _)) => {
                tracing::warn!("WhatsApp: R2 respondió {status} al leer {storage_key}; se intenta disco local");
            }
            Err(e) => {
                tracing::warn!("WhatsApp: error de R2 al leer {storage_key}: {e:?}; se intenta disco local");
            }
        }
    }
    let path = PathBuf::from(&cfg.media_dir).join(storage_key);
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| ApiError::NotFound("Comprobante no encontrado en almacenamiento.".into()))?;
    Ok((bytes, mime))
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

    #[test]
    fn firma_sigv4_vector_aws() {
        // Ejemplo oficial de AWS (get-vanilla): firma conocida para
        // GET iam.amazonaws.com/?Action=ListUsers&Version=2010-05-08
        let mut headers = BTreeMap::new();
        headers.insert(
            "content-type".to_string(),
            "application/x-www-form-urlencoded; charset=utf-8".to_string(),
        );
        headers.insert("host".to_string(), "iam.amazonaws.com".to_string());
        headers.insert("x-amz-date".to_string(), "20150830T123600Z".to_string());
        let auth = sigv4_authorization(
            "GET",
            "/",
            "Action=ListUsers&Version=2010-05-08",
            &headers,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "AKIDEXAMPLE",
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
            "us-east-1",
            "iam",
            "20150830",
            "20150830T123600Z",
        );
        assert!(auth.ends_with(
            "Signature=5d672d79c15b13162d9279b0855cfba6789a8edb4c82c400e06b5924a6f2b5d7"
        ));
    }

    #[test]
    fn extrae_unidad_torre_y_apto_del_texto() {
        let m = extraer_unidad_de_texto("Hola, soy Ana (Torre 4 1204). Pagué hoy, adjunto foto.")
            .unwrap();
        assert_eq!(m.torre.as_deref(), Some("4"));
        assert_eq!(m.numero, "1204");

        let m = extraer_unidad_de_texto("apto 707 torre 2").unwrap();
        assert_eq!(m.torre.as_deref(), Some("2"));
        assert_eq!(m.numero, "707");

        let m = extraer_unidad_de_texto("T1-APTO 101").unwrap();
        assert_eq!(m.torre.as_deref(), Some("1"));
        assert_eq!(m.numero, "101");

        let m = extraer_unidad_de_texto("T4-402").unwrap();
        assert_eq!(m.torre.as_deref(), Some("4"));
        assert_eq!(m.numero, "402");

        let m = extraer_unidad_de_texto("Torre A Apto 209 pago hoy").unwrap();
        assert_eq!(m.torre.as_deref(), Some("A"));
        assert_eq!(m.numero, "209");

        // Sin torre ni apto no se inventa nada (la referencia bancaria no es unidad).
        assert!(extraer_unidad_de_texto("Pagué ref 76091781 gracias").is_none());
        assert!(extraer_unidad_de_texto("Adjunto mi comprobante").is_none());
    }
}
