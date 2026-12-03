use crate::error::ApiError;
use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use aes_gcm::aead::rand_core::RngCore;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};

const ENC_PREFIX: &str = "enc:v1:";
const NONCE_LEN: usize = 12;
const DEFAULT_FALLBACK_SECRET: &str = "vertika-dev-secret-change-in-prod";

pub fn has_dedicated_encryption_key() -> bool {
    std::env::var("APP_ENCRYPTION_KEY")
        .ok()
        .is_some_and(|v| !v.trim().is_empty())
}

fn secret_box_key() -> [u8; 32] {
    let raw_key = std::env::var("APP_ENCRYPTION_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::env::var("AUTH_SECRET")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| DEFAULT_FALLBACK_SECRET.to_string());

    let mut hasher = Sha256::new();
    hasher.update(b"vertika-secret-box-v1:");
    hasher.update(raw_key.as_bytes());
    let digest = hasher.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&digest);
    key
}

pub fn encrypt_secret(plaintext: &str) -> Result<String, ApiError> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    if plaintext.starts_with(ENC_PREFIX) {
        return Ok(plaintext.to_string());
    }

    let key = secret_box_key();
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| ApiError::Internal(format!("No se pudo inicializar cifrado AES-256-GCM: {e}")))?;

    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|e| ApiError::Internal(format!("Error cifrando secreto de pasarela: {e}")))?;

    let mut combined = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&ciphertext);

    Ok(format!("{ENC_PREFIX}{}", URL_SAFE_NO_PAD.encode(combined)))
}

pub fn decrypt_secret(stored: &str) -> Result<String, ApiError> {
    if stored.is_empty() {
        return Ok(String::new());
    }
    if !stored.starts_with(ENC_PREFIX) {
        return Ok(stored.to_string());
    }

    let b64 = &stored[ENC_PREFIX.len()..];
    let combined = URL_SAFE_NO_PAD
        .decode(b64)
        .map_err(|_| ApiError::Internal("Secreto cifrado inválido (base64 corrupto).".into()))?;

    if combined.len() < NONCE_LEN + 16 {
        return Err(ApiError::Internal(
            "Secreto cifrado inválido (longitud insuficiente).".into(),
        ));
    }

    let (nonce_bytes, ciphertext) = combined.split_at(NONCE_LEN);
    let key = secret_box_key();
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| ApiError::Internal(format!("No se pudo inicializar descifrado AES-256-GCM: {e}")))?;
    let nonce = Nonce::from_slice(nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| ApiError::Internal("No se pudo descifrar el secreto almacenado.".into()))?;

    String::from_utf8(plaintext)
        .map_err(|_| ApiError::Internal("Secreto descifrado no contiene UTF-8 válido.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip_and_idempotent() {
        let plain = "prod_integrity_secret_abc123456";
        let enc1 = encrypt_secret(plain).expect("encrypt");
        assert!(enc1.starts_with(ENC_PREFIX));
        assert_ne!(enc1, plain);

        let enc2 = encrypt_secret(&enc1).expect("idempotent encrypt");
        assert_eq!(enc1, enc2);

        let dec = decrypt_secret(&enc1).expect("decrypt");
        assert_eq!(dec, plain);

        assert_eq!(encrypt_secret("").unwrap(), "");
        assert_eq!(decrypt_secret("").unwrap(), "");
    }

    #[test]
    fn decrypt_legacy_plaintext_passthrough() {
        let legacy = "test_events_secret_sin_prefijo";
        assert_eq!(decrypt_secret(legacy).unwrap(), legacy);
    }

    #[test]
    fn decrypt_detects_tampering() {
        let enc = encrypt_secret("mi_secreto_wompi").expect("encrypt");
        let mut bytes = URL_SAFE_NO_PAD.decode(&enc[ENC_PREFIX.len()..]).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        let tampered = format!("{ENC_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes));
        assert!(decrypt_secret(&tampered).is_err());
    }
}
