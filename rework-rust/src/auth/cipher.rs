//! What a session hides: its Discord tokens, encrypted as the bot does.
use aes_gcm::{
    Aes256Gcm,
    aead::{Aead, KeyInit},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{
    prelude::{Deserialize, Serialize, Sha256},
    sha2::Digest,
};

use super::session::SessionError;
use crate::{common::crypto::random_bytes, settings::SETTINGS};

const TAG_LENGTH: usize = 16;

/// AES-256-GCM, each part in unpadded URL-safe base64.
#[derive(Serialize, Deserialize)]
pub struct Encrypted {
    iv: String,
    tag: String,
    value: String,
}

fn session_cipher() -> Option<Aes256Gcm> {
    if SETTINGS.jwt_secret.is_empty() {
        return None;
    }
    let key = Sha256::digest(format!("kotbo-dashboard-session:{}", SETTINGS.jwt_secret));
    Aes256Gcm::new_from_slice(&key).ok()
}

pub fn encrypt(text: &str) -> Result<Encrypted, SessionError> {
    let iv = random_bytes::<12>().ok_or(SessionError::Encryption)?;
    let cipher = session_cipher().ok_or(SessionError::Encryption)?;
    // The tag comes last; the bot keeps it apart.
    let sealed = cipher
        .encrypt(&iv.into(), text.as_bytes())
        .map_err(|_| SessionError::Encryption)?;
    let (value, tag) = sealed
        .split_last_chunk::<TAG_LENGTH>()
        .ok_or(SessionError::Encryption)?;
    Ok(Encrypted {
        iv: URL_SAFE_NO_PAD.encode(iv),
        tag: URL_SAFE_NO_PAD.encode(tag),
        value: URL_SAFE_NO_PAD.encode(value),
    })
}

/// `None` for a value altered or encrypted with another `JWT_SECRET`.
pub fn decrypt(encrypted: &Encrypted) -> Option<String> {
    let iv: [u8; 12] = URL_SAFE_NO_PAD
        .decode(&encrypted.iv)
        .ok()?
        .try_into()
        .ok()?;
    let mut sealed = URL_SAFE_NO_PAD.decode(&encrypted.value).ok()?;
    sealed.extend(URL_SAFE_NO_PAD.decode(&encrypted.tag).ok()?);
    let text = session_cipher()?
        .decrypt(&iv.into(), sealed.as_slice())
        .ok()?;
    String::from_utf8(text).ok()
}
