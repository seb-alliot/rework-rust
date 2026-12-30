//! Who may suggest something, and how often.
use runique::chrono::TimeDelta;
use runique::{prelude::NaiveDateTime, translation::Lang};

use super::{creation::Author, overview::OwnSettings};
use base_writing::format::{created_at_of_id, filled};

/// Why the author can't suggest anything now, in `lang`; `None` when they can. Who manages
/// the server always can. `last` is when they last suggested something.
pub(crate) fn refusal(
    settings: &OwnSettings<'_>,
    author: &Author<'_>,
    last: Option<NaiveDateTime>,
    now: NaiveDateTime,
    lang: Lang,
) -> Option<String> {
    let word = |key: &str| {
        lang.get(&format!("bot.b5_suggestion_err_{key}"))
            .into_owned()
    };
    if author.manages_server {
        return None;
    }
    let allowed = settings.allowed_role_ids;
    if !allowed.is_empty() && !author.role_ids.iter().any(|id| allowed.contains(id)) {
        return Some(word("role"));
    }
    // A date nobody gives proves nothing.
    let is_too_recent = |since: Option<NaiveDateTime>, days: i32| {
        days > 0 && since.is_none_or(|since| now - since < TimeDelta::days(i64::from(days)))
    };
    let days = settings.min_account_age_days;
    if is_too_recent(created_at_of_id(author.user_id), days) {
        let days = days.to_string();
        return Some(filled(word("account_too_new"), "days", &days));
    }
    let days = settings.min_member_days;
    if is_too_recent(author.joined_at, days) {
        let days = days.to_string();
        return Some(filled(word("member_too_new"), "days", &days));
    }
    if settings.cooldown_minutes <= 0 {
        return None;
    }
    let again_at = last? + TimeDelta::minutes(i64::from(settings.cooldown_minutes));
    let wait = (again_at - now).num_milliseconds();
    if wait <= 0 {
        return None;
    }
    let minutes = (wait as u64).div_ceil(60_000).to_string();
    Some(filled(word("cooldown"), "minutes", &minutes))
}
