//! How long a channel lasted, in words.
use runique::{prelude::Utc, translation::Lang};

use base_writing::format::created_at_of_id;
use discord_shared::language::said_with;

/// `None` for an identifier that isn't Discord's.
pub fn of_channel(channel_id: &str, lang: Lang) -> Option<String> {
    let lasted = Utc::now().naive_utc() - created_at_of_id(channel_id)?;
    Some(in_words(lasted.num_milliseconds(), lang))
}

/// `count` / `size`, to the nearest.
fn rounded(count: i64, size: i64) -> i64 {
    (count + size / 2).div_euclid(size)
}

pub fn in_words(milliseconds: i64, lang: Lang) -> String {
    let words = |unit: &str, count: i64| {
        let key = format!("panel_tempvoice_duration_{unit}");
        said_with(lang, &key, &[("count", &count.to_string())])
    };
    let one_or_more = |one: &str, more: &str, count: i64| {
        let unit = if count > 1 { more } else { one };
        words(unit, count)
    };
    let minutes = Ord::max(rounded(milliseconds, 60_000), 1);
    if minutes < 60 {
        return words("min", minutes);
    }
    let hours = rounded(minutes, 60);
    if hours < 24 {
        return words("hour", hours);
    }
    let days = rounded(hours, 24);
    if days < 31 {
        return one_or_more("day", "days", days);
    }
    let months = rounded(days, 30);
    if months < 12 {
        return one_or_more("month", "months", months);
    }
    one_or_more("year", "years", rounded(months, 12))
}
