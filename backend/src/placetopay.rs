use base64::Engine;
use chrono::{Duration, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::auth;
use crate::error::ApiError;

#[derive(Debug, Clone)]
pub struct PlacetoPayConfig {
    pub login: String,
    pub secret_key: String,
    pub base_url: String,
    pub sandbox: bool,
}

#[derive(Debug, Clone)]
pub struct PlacetoPaySessionInput {
    pub reference: String,
    pub description: String,
    pub total_cop: Decimal,
    pub buyer_name: String,
    pub buyer_email: String,
    pub buyer_document: String,
    pub return_url: String,
    pub ip_address: String,
    pub user_agent: String,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct PlacetoPaySessionResult {
    pub request_id: i64,
    pub process_url: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct PlacetoPayQueryResult {
    pub request_id: i64,
    pub reference: String,
    pub status: String,
    pub reason: String,
    pub message: String,
    pub date: String,
    pub internal_reference: Option<String>,
    pub authorization: Option<String>,
    pub amount_in_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacetoPayTestResult {
    pub ok: bool,
    pub configured: bool,
    pub environment: String,
    pub base_url: String,
    pub status: String,
    pub message: String,
}

pub fn resolve_base_url(custom_url: &str, sandbox: bool) -> Result<String, ApiError> {
    let trimmed = custom_url.trim().trim_end_matches('/');
    if !trimmed.is_empty() {
        if !trimmed.starts_with("https://") {
            return Err(ApiError::unprocessable(
                "La URL personalizada de PlacetoPay / banco debe iniciar por https://",
            ));
        }
        return Ok(trimmed.to_string());
    }
    if sandbox {
        Ok("https://checkout-test.placetopay.com".to_string())
    } else {
        Ok("https://checkout.placetopay.com".to_string())
    }
}

pub fn build_wsse_auth_deterministic(
    login: &str,
    secret_key: &str,
    nonce_raw: &str,
    seed: &str,
) -> Value {
    let mut hasher = Sha256::new();
    hasher.update(nonce_raw.as_bytes());
    hasher.update(seed.as_bytes());
    hasher.update(secret_key.as_bytes());
    let tran_key = base64::engine::general_purpose::STANDARD.encode(hasher.finalize());
    let nonce_b64 = base64::engine::general_purpose::STANDARD.encode(nonce_raw.as_bytes());
    json!({
        "login": login.trim(),
        "tranKey": tran_key,
        "nonce": nonce_b64,
        "seed": seed,
    })
}

pub fn build_wsse_auth(login: &str, secret_key: &str) -> Value {
    let nonce_raw = Uuid::new_v4().simple().to_string();
    let seed = Utc::now().to_rfc3339();
    build_wsse_auth_deterministic(login, secret_key, &nonce_raw, &seed)
}

/// Pure-Rust RFC 3174 / FIPS 180-4 SHA-1 hex digest for legacy PlacetoPay webhook signatures.
pub fn sha1_hex(input: &[u8]) -> String {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut data = input.to_vec();
    data.push(0x80);
    while (data.len() % 64) != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in data.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

fn constant_time_eq_ascii_ignore_case(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x.to_ascii_lowercase() ^ y.to_ascii_lowercase();
    }
    diff == 0
}

pub fn verify_webhook_signature(
    request_id: i64,
    status: &str,
    date: &str,
    signature: &str,
    secret_key: &str,
) -> Result<(), ApiError> {
    let sec = secret_key.trim();
    if sec.is_empty() {
        return Err(ApiError::Unauthorized(
            "La copropiedad no tiene configurado placetopaySecretKey para verificar webhooks."
                .into(),
        ));
    }
    let sig = signature.trim();
    if sig.is_empty() {
        return Err(ApiError::Unauthorized(
            "Notificación PlacetoPay sin firma criptográfica.".into(),
        ));
    }

    let concat = format!("{request_id}{}{}{}", status.trim(), date.trim(), sec);
    let valid = if sig.len() >= 7 && sig[..7].eq_ignore_ascii_case("sha256:") {
        let received = sig[7..].trim();
        let expected = auth::sha256_hex(&concat);
        constant_time_eq_ascii_ignore_case(&expected, received)
    } else {
        let expected = sha1_hex(concat.as_bytes());
        constant_time_eq_ascii_ignore_case(&expected, sig)
    };

    if !valid {
        return Err(ApiError::Unauthorized(
            "Firma criptográfica de webhook PlacetoPay inválida.".into(),
        ));
    }
    Ok(())
}

fn build_http_client() -> Result<reqwest::Client, ApiError> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| ApiError::Internal(format!("No se pudo inicializar cliente HTTP: {e}")))
}

pub async fn create_session(
    cfg: &PlacetoPayConfig,
    input: &PlacetoPaySessionInput,
) -> Result<PlacetoPaySessionResult, ApiError> {
    if cfg.login.trim().is_empty() || cfg.secret_key.trim().is_empty() {
        return Err(ApiError::unprocessable(
            "Falta configurar Login o Secret Key de PlacetoPay en la copropiedad.",
        ));
    }
    let base_url = resolve_base_url(&cfg.base_url, cfg.sandbox)?;
    let endpoint = format!("{base_url}/api/session");
    let total_f64 = input.total_cop.round_dp(2).to_f64().unwrap_or(0.0);
    let expiration = (Utc::now() + Duration::minutes(30)).to_rfc3339();

    let mut buyer = serde_json::Map::new();
    let buyer_name = input.buyer_name.trim();
    buyer.insert(
        "name".into(),
        json!(if buyer_name.is_empty() {
            "Propietario Copropiedad"
        } else {
            buyer_name
        }),
    );
    if !input.buyer_email.trim().is_empty() {
        buyer.insert("email".into(), json!(input.buyer_email.trim()));
    }
    if !input.buyer_document.trim().is_empty() {
        buyer.insert("document".into(), json!(input.buyer_document.trim()));
        buyer.insert("documentType".into(), json!("CC"));
    }

    let ip = if input.ip_address.trim().is_empty() {
        "127.0.0.1"
    } else {
        input.ip_address.trim()
    };
    let ua = if input.user_agent.trim().is_empty() {
        "VertikaPortal/1.0"
    } else {
        input.user_agent.trim()
    };

    let payload = json!({
        "locale": "es_CO",
        "auth": build_wsse_auth(&cfg.login, &cfg.secret_key),
        "buyer": Value::Object(buyer),
        "payment": {
            "reference": input.reference,
            "description": input.description,
            "amount": {
                "currency": "COP",
                "total": total_f64,
            }
        },
        "expiration": expiration,
        "returnUrl": input.return_url,
        "ipAddress": ip,
        "userAgent": ua,
    });

    let client = build_http_client()?;
    let resp = client
        .post(&endpoint)
        .json(&payload)
        .send()
        .await
        .map_err(|e| ApiError::Internal(format!("Error conectando con PlacetoPay: {e}")))?;

    let http_status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| ApiError::Internal(format!("Respuesta PlacetoPay inválida: {e}")))?;

    let status_val = body
        .pointer("/status/status")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let message = body
        .pointer("/status/message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let request_id = body.get("requestId").and_then(|v| v.as_i64()).unwrap_or(0);
    let process_url = body
        .get("processUrl")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    if !http_status.is_success()
        || !status_val.eq_ignore_ascii_case("OK")
        || request_id <= 0
        || process_url.is_empty()
    {
        let detail = if message.is_empty() {
            format!("HTTP {}", http_status.as_u16())
        } else {
            message
        };
        return Err(ApiError::unprocessable(&format!(
            "PlacetoPay no pudo crear la sesión de pago: {detail}"
        )));
    }

    Ok(PlacetoPaySessionResult {
        request_id,
        process_url,
        status: status_val,
        message,
    })
}

pub async fn query_session(
    cfg: &PlacetoPayConfig,
    request_id: i64,
) -> Result<PlacetoPayQueryResult, ApiError> {
    if cfg.login.trim().is_empty() || cfg.secret_key.trim().is_empty() {
        return Err(ApiError::unprocessable(
            "Falta configurar Login o Secret Key de PlacetoPay en la copropiedad.",
        ));
    }
    let base_url = resolve_base_url(&cfg.base_url, cfg.sandbox)?;
    let endpoint = format!("{base_url}/api/session/{request_id}");
    let payload = json!({
        "auth": build_wsse_auth(&cfg.login, &cfg.secret_key),
    });

    let client = build_http_client()?;
    let resp = client
        .post(&endpoint)
        .json(&payload)
        .send()
        .await
        .map_err(|e| ApiError::Internal(format!("Error consultando sesión PlacetoPay: {e}")))?;

    let http_status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| ApiError::Internal(format!("Respuesta PlacetoPay inválida: {e}")))?;

    if !http_status.is_success() && body.get("status").is_none() {
        return Err(ApiError::Internal(format!(
            "PlacetoPay devolvió HTTP {} al consultar sesión {request_id}.",
            http_status.as_u16()
        )));
    }

    let status_val = body
        .pointer("/status/status")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_uppercase();
    let reason = body
        .pointer("/status/reason")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let message = body
        .pointer("/status/message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let date = body
        .pointer("/status/date")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let reference = body
        .pointer("/request/payment/reference")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let payments = body
        .get("payment")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let chosen = payments
        .iter()
        .find(|p| {
            p.pointer("/status/status")
                .and_then(|s| s.as_str())
                .map(|s| s.eq_ignore_ascii_case("APPROVED"))
                .unwrap_or(false)
        })
        .or_else(|| payments.first());

    let internal_reference = chosen
        .and_then(|p| p.get("internalReference"))
        .and_then(|v| match v {
            Value::Number(n) => Some(n.to_string()),
            Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            _ => None,
        });
    let authorization = chosen
        .and_then(|p| p.get("authorization"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let total_val = chosen
        .and_then(|p| {
            p.pointer("/amount/from/total")
                .or_else(|| p.pointer("/amount/to/total"))
        })
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let amount_in_cents = (total_val * 100.0).round() as i64;

    Ok(PlacetoPayQueryResult {
        request_id,
        reference,
        status: status_val,
        reason,
        message,
        date,
        internal_reference,
        authorization,
        amount_in_cents,
    })
}

fn api_error_msg(err: ApiError) -> String {
    match err {
        ApiError::BadRequest(m)
        | ApiError::Unauthorized(m)
        | ApiError::Forbidden(m)
        | ApiError::NotFound(m)
        | ApiError::Conflict(m)
        | ApiError::TooManyRequests(m)
        | ApiError::ServiceUnavailable(m)
        | ApiError::Internal(m) => m,
        ApiError::Unprocessable { message, .. } => message,
    }
}

pub async fn test_credentials(cfg: &PlacetoPayConfig) -> PlacetoPayTestResult {
    let base_url = match resolve_base_url(&cfg.base_url, cfg.sandbox) {
        Ok(u) => u,
        Err(e) => {
            return PlacetoPayTestResult {
                ok: false,
                configured: false,
                environment: if cfg.sandbox {
                    "Sandbox".into()
                } else {
                    "Producción".into()
                },
                base_url: cfg.base_url.trim().to_string(),
                status: "INVALID_URL".into(),
                message: api_error_msg(e),
            };
        }
    };
    let env_label = if cfg.sandbox {
        "Sandbox".to_string()
    } else {
        "Producción".to_string()
    };

    if cfg.login.trim().is_empty() || cfg.secret_key.trim().is_empty() {
        return PlacetoPayTestResult {
            ok: false,
            configured: false,
            environment: env_label,
            base_url,
            status: "NOT_CONFIGURED".into(),
            message: "Falta configurar PlacetoPay Login o Secret Key (tranKey) en esta copropiedad.".into(),
        };
    }

    let client = match build_http_client() {
        Ok(c) => c,
        Err(e) => {
            return PlacetoPayTestResult {
                ok: false,
                configured: true,
                environment: env_label,
                base_url,
                status: "HTTP_ERROR".into(),
                message: api_error_msg(e),
            };
        }
    };

    let endpoint = format!("{base_url}/api/session/0");
    let payload = json!({
        "auth": build_wsse_auth(&cfg.login, &cfg.secret_key),
    });

    match client.post(&endpoint).json(&payload).send().await {
        Ok(resp) => {
            let http_status = resp.status();
            let body: Value = resp.json().await.unwrap_or(Value::Null);
            let st = body
                .pointer("/status/status")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let reason = body
                .pointer("/status/reason")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let msg = body
                .pointer("/status/message")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let lower_msg = msg.to_lowercase();
            let auth_failed = http_status == reqwest::StatusCode::UNAUTHORIZED
                || reason == "401"
                || lower_msg.contains("autentic")
                || lower_msg.contains("auth")
                || lower_msg.contains("credencial")
                || lower_msg.contains("login")
                || lower_msg.contains("trankey");

            if auth_failed {
                return PlacetoPayTestResult {
                    ok: false,
                    configured: true,
                    environment: env_label,
                    base_url,
                    status: if st.is_empty() { "UNAUTHORIZED".into() } else { st },
                    message: if msg.is_empty() {
                        "PlacetoPay rechazó las credenciales WSSE (Login o Secret Key incorrectos).".into()
                    } else {
                        msg
                    },
                };
            }

            if http_status.is_success()
                || http_status == reqwest::StatusCode::NOT_FOUND
                || reason == "404"
                || st.eq_ignore_ascii_case("FAILED")
                || st.eq_ignore_ascii_case("NOT_FOUND")
            {
                return PlacetoPayTestResult {
                    ok: true,
                    configured: true,
                    environment: env_label,
                    base_url,
                    status: if st.is_empty() { "OK".into() } else { st },
                    message: "Conexión y autenticación WSSE verificadas con PlacetoPay.".into(),
                };
            }

            PlacetoPayTestResult {
                ok: false,
                configured: true,
                environment: env_label,
                base_url,
                status: if st.is_empty() {
                    format!("HTTP_{}", http_status.as_u16())
                } else {
                    st
                },
                message: if msg.is_empty() {
                    format!("Respuesta inesperada HTTP {} de PlacetoPay.", http_status.as_u16())
                } else {
                    msg
                },
            }
        }
        Err(e) => PlacetoPayTestResult {
            ok: false,
            configured: true,
            environment: env_label,
            base_url,
            status: "NETWORK_ERROR".into(),
            message: format!("No fue posible conectar con PlacetoPay: {e}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_matches_nist_vectors() {
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            sha1_hex(b"abc"),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
    }

    #[test]
    fn wsse_auth_matches_expected_base64_sha256() {
        let auth_val = build_wsse_auth_deterministic(
            "6dd490faf9cb87a9862245da41170ff2",
            "024h1IlD",
            "1234567890",
            "2026-12-07T18:00:00-05:00",
        );
        assert_eq!(auth_val["login"], "6dd490faf9cb87a9862245da41170ff2");
        assert_eq!(auth_val["nonce"], "MTIzNDU2Nzg5MA==");
        assert_eq!(auth_val["seed"], "2026-12-07T18:00:00-05:00");

        let mut h = Sha256::new();
        h.update(b"12345678902026-12-07T18:00:00-05:00024h1IlD");
        let expected_trankey = base64::engine::general_purpose::STANDARD.encode(h.finalize());
        assert_eq!(auth_val["tranKey"], expected_trankey);
    }

    #[test]
    fn webhook_signature_verifies_sha256_and_legacy_sha1() {
        let req_id = 45678_i64;
        let status = "APPROVED";
        let date = "2026-12-07T18:10:00-05:00";
        let secret = "p2p_secret_test_key";
        let payload = format!("{req_id}{status}{date}{secret}");

        let sha256_sig = format!("sha256:{}", auth::sha256_hex(&payload).to_uppercase());
        assert!(verify_webhook_signature(req_id, status, date, &sha256_sig, secret).is_ok());

        let sha1_sig = sha1_hex(payload.as_bytes());
        assert!(verify_webhook_signature(req_id, status, date, &sha1_sig, secret).is_ok());

        let bad_sig = format!("sha256:{}", "0".repeat(64));
        assert!(verify_webhook_signature(req_id, status, date, &bad_sig, secret).is_err());
        assert!(verify_webhook_signature(req_id, status, date, &sha256_sig, "").is_err());
    }

    #[test]
    fn resolves_sandbox_prod_and_custom_https_urls() {
        assert_eq!(
            resolve_base_url("", true).unwrap(),
            "https://checkout-test.placetopay.com"
        );
        assert_eq!(
            resolve_base_url("", false).unwrap(),
            "https://checkout.placetopay.com"
        );
        assert_eq!(
            resolve_base_url("https://checkout.avalpaycenter.com/ ", false).unwrap(),
            "https://checkout.avalpaycenter.com"
        );
        assert!(resolve_base_url("http://insecure.example.com", true).is_err());
    }
}
