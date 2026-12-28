//! Why an event wasn't delivered, or a webhook turned off, in the visitor's
//! language. The database keeps the French sentence, which the bot writes too:
//! it is recognized here, those of before included.
use std::borrow::Cow;

use runique::translation::{Lang, t, tf};

const SENTENCES: [&str; 6] = [
    "api.webhook_failed_disabled",
    "api.webhook_failed_address",
    "api.webhook_failed_secret",
    "api.webhook_failed_internal_domain",
    "api.webhook_url_internal",
    "api.webhook_url_port",
];

/// Those around a value: a domain, or a number.
const SENTENCES_WITH_A_VALUE: [&str; 4] = [
    "api.webhook_failed_timeout",
    "api.webhook_failed_unknown_domain",
    "api.webhook_failed_silent_domain",
    "api.webhook_cut",
];

/// `key` as the database keeps it.
pub(crate) fn kept(key: &str) -> Cow<'static, str> {
    Lang::from("fr").get(key)
}

/// The same around `value`.
pub(crate) fn kept_with(key: &str, value: &str) -> String {
    Lang::from("fr").format(key, &[value])
}

/// `why` in the visitor's language. What isn't one of ours, as an error of the
/// HTTP client, stays as it is.
pub(crate) fn translated(why: &str) -> Cow<'_, str> {
    if let Some(key) = SENTENCES.into_iter().find(|key| kept(key) == why) {
        return t(key);
    }
    let with_a_value = SENTENCES_WITH_A_VALUE.into_iter().find_map(|key| {
        let french = kept(key);
        let (before, after) = french.split_once("{}")?;
        let value = why.strip_prefix(before)?.strip_suffix(after)?;
        Some(tf(key, &[value]).into())
    });
    with_a_value.unwrap_or(Cow::Borrowed(why))
}
