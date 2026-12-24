//! What a session hides: its Discord tokens, encrypted as the bot does.
use super::session::SessionError;
pub use crate::common::security::cipher::Encrypted;
use crate::{common::security::cipher, settings::SETTINGS};

fn session_key() -> Option<String> {
    let secret = SETTINGS.jwt_secret.as_str();
    (!secret.is_empty()).then(|| format!("kotbo-dashboard-session:{secret}"))
}

pub fn encrypt(text: &str) -> Result<Encrypted, SessionError> {
    session_key()
        .and_then(|key| cipher::encrypt(&key, text))
        .ok_or(SessionError::Encryption)
}

/// `None` for a value altered or encrypted with another `JWT_SECRET`.
pub fn decrypt(encrypted: &Encrypted) -> Option<String> {
    cipher::decrypt(&session_key()?, encrypted)
}
