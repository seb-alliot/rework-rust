//! The secrets the servers entrust to the bot, encrypted in the database
//! (`secretBox.ts`).
use super::cipher::{self, Encrypted};
use crate::settings::SETTINGS;

const PREFIX: &str = "enc:v1:";

fn key() -> Option<String> {
    let secret = SETTINGS.secrets_key.as_deref()?;
    Some(format!("kotbo-secret-box:{secret}"))
}

/// Whether secrets can be kept: without a key, none is written.
pub fn is_available() -> bool {
    SETTINGS.secrets_key.is_some()
}

/// `None` when it can't be encrypted.
pub fn seal(secret: &str) -> Option<String> {
    let Encrypted { iv, tag, value } = cipher::encrypt(&key()?, secret)?;
    Some(format!("{PREFIX}{iv}.{tag}.{value}"))
}

/// `None` for a secret altered or sealed with another key. One written before
/// they were encrypted is given as it is.
pub fn open(stored: &str) -> Option<String> {
    let Some(sealed) = stored.strip_prefix(PREFIX) else {
        return Some(stored.to_string());
    };
    let mut parts = sealed.split('.').map(str::to_string);
    let encrypted = Encrypted {
        iv: parts.next()?,
        tag: parts.next()?,
        value: parts.next()?,
    };
    cipher::decrypt(&key()?, &encrypted)
}
