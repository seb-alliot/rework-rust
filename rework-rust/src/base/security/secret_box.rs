//! The secrets the servers entrust to the bot, encrypted in the database
//! (`secretBox.ts`).
use std::sync::LazyLock;

use super::cipher::{self, Encrypted};
use base_settings::SETTINGS;

const PREFIX: &str = "enc:v1:";

static KEY: LazyLock<Option<String>> = LazyLock::new(|| {
    let secret = SETTINGS.secrets_key.as_deref()?;
    Some(format!("kotbo-secret-box:{secret}"))
});

static WELLBEING_KEY: LazyLock<Option<String>> = LazyLock::new(|| {
    let secret = SETTINGS.wellbeing_key.as_deref()?;
    Some(format!("kotbo-wellbeing:{secret}"))
});

/// Whether secrets can be kept: without a key, none is written.
pub fn is_available() -> bool {
    SETTINGS.secrets_key.is_some()
}

/// `None` when it can't be encrypted.
pub fn seal(secret: &str) -> Option<String> {
    Some(written(&cipher::encrypt(KEY.as_deref()?, secret)?))
}

fn written(Encrypted { iv, tag, value }: &Encrypted) -> String {
    format!("{PREFIX}{iv}.{tag}.{value}")
}

/// `None` for a secret altered or sealed with another key. One written before
/// they were encrypted is given as it is.
pub fn open(stored: &str) -> Option<String> {
    let Some((iv, tag, value)) = sealed_parts(stored)? else {
        return Some(stored.to_string());
    };
    cipher::decrypt_parts(KEY.as_deref()?, iv, tag, value)
}

/// The same for a text of a support team, bound to its `context`: a server or
/// a case.
pub fn open_wellbeing(stored: &str, context: &str) -> Option<String> {
    let Some((iv, tag, value)) = sealed_parts(stored)? else {
        return Some(stored.to_string());
    };
    cipher::decrypt_bound(WELLBEING_KEY.as_deref()?, context, iv, tag, value)
}

/// Seals a text of a support team for [`open_wellbeing`]; `None` without a key.
pub fn seal_wellbeing(text: &str, context: &str) -> Option<String> {
    Some(written(&cipher::encrypt_bound(
        WELLBEING_KEY.as_deref()?,
        context,
        text,
    )?))
}

/// What a sealed text is made of: `Some(None)` for one that isn't sealed,
/// `None` for one cut short.
fn sealed_parts(stored: &str) -> Option<Option<(&str, &str, &str)>> {
    let Some(sealed) = stored.strip_prefix(PREFIX) else {
        return Some(None);
    };
    let mut parts = sealed.split('.');
    Some(Some((parts.next()?, parts.next()?, parts.next()?)))
}
