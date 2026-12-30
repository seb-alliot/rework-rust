//! What a session hides: its Discord tokens, encrypted as the bot does.
use std::sync::LazyLock;

use super::session_error::SessionError;
use base_security::cipher;
pub use base_security::cipher::Encrypted;
use base_settings::SETTINGS;

static SESSION_KEY: LazyLock<Option<String>> = LazyLock::new(|| {
    let secret = SETTINGS.jwt_secret.as_str();
    (!secret.is_empty()).then(|| format!("kotbo-dashboard-session:{secret}"))
});

pub fn encrypt(text: &str) -> Result<Encrypted, SessionError> {
    SESSION_KEY
        .as_deref()
        .and_then(|key| cipher::encrypt(key, text))
        .ok_or(SessionError::Encryption)
}

/// `None` for a value altered or encrypted with another `JWT_SECRET`.
pub fn decrypt(encrypted: &Encrypted) -> Option<String> {
    cipher::decrypt(SESSION_KEY.as_deref()?, encrypted)
}
