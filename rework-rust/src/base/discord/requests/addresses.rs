//! What may go in an address of Discord: an identifier sent by a visitor must
//! never lead to another place.
use crate::DiscordError;
use base_writing::format::is_discord_id;

/// As Discord answers about what doesn't exist.
fn not_found() -> DiscordError {
    DiscordError::Refused(404)
}

/// `id` when it is one of Discord's identifiers.
pub(crate) fn checked_id(id: &str) -> Result<&str, DiscordError> {
    if is_discord_id(id) {
        Ok(id)
    } else {
        Err(not_found())
    }
}

/// `path` when it only holds names and identifiers, then what is asked about.
pub(super) fn checked(path: &str) -> Result<&str, DiscordError> {
    let (place, question) = path.split_once('?').unwrap_or((path, ""));
    // The one address with a file name.
    let place = place.strip_suffix(".json").unwrap_or(place);
    let is_safe = place
        .strip_prefix('/')
        .is_some_and(|place| place.split('/').all(is_safe_part))
        && question
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'#' | b'\\'));
    if is_safe { Ok(path) } else { Err(not_found()) }
}

/// An empty part, or a dot written plainly or not, would climb to another place.
fn is_safe_part(part: &str) -> bool {
    let is_plain =
        |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'@' | b'%');
    let lower = part.to_ascii_lowercase();
    !part.is_empty()
        && part.bytes().all(is_plain)
        && !["%2e", "%2f", "%5c"]
            .iter()
            .any(|hidden| lower.contains(hidden))
}
