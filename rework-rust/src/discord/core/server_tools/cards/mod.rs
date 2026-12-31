//! The cards of a role, a channel or an emoji: `/role info`, `/channel info`,
//! `/emojis info`, and the buttons of the journals.
mod channels;
mod dangerous;
mod emojis;
mod kotbo_settings;
mod roles;

use runique::translation::Lang;

use base_writing::format::created_at_of_id;
use discord_shared::language::said_with;

pub use channels::of_channel;
pub use emojis::{kind_of_emoji, of_emoji};
pub use roles::of_role;

/// What Discord takes in a field of an embed.
const LONGEST_FIELD: usize = 1024;

type Field = (String, String, bool);

/// How many of a list weren't named.
pub fn and_more(lang: Lang, count: usize) -> String {
    said_with(lang, "c6_info_and_more", &[("count", &count.to_string())])
}

/// The day something of Discord was made, as each reader sees it.
fn day_of(id: &str) -> String {
    let made_at = created_at_of_id(id).unwrap_or_default();
    format!("<t:{}:D>", made_at.and_utc().timestamp())
}
