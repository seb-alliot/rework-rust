//! The messages sent one after the other in the thread: a part of `WelcomeThread`. They
//! replace those of the server all at once.
use runique::{prelude::*, translation::t};

use super::{cut, not_saved, row_field};
use entities_servers::welcome_thread_step::ActiveModel;
use form_shared::settings_parts::{ids_sent, several_ids};

/// The messages, by their number, in their order.
const ORDER: &str = "step";
/// The bot's own limits.
const MOST: usize = 20;
const LONGEST: usize = 2000;
/// In milliseconds, before a message is sent.
const USUAL_DELAY: f64 = 3000.0;
const LEAST_DELAY: f64 = 250.0;
const LONGEST_DELAY: f64 = 120_000.0;

pub(super) fn register(form: &mut Forms) {
    several_ids(form, ORDER);
}

/// The rows of the server `guild_id`, or why they can't be saved. `sent`: everything
/// the form holds.
pub(super) fn rows(
    form: &Forms,
    sent: &StrMap,
    guild_id: &str,
) -> Result<Vec<ActiveModel>, String> {
    let numbers = ids_sent(form, ORDER);
    if numbers.len() > MOST {
        return Err(not_saved());
    }
    let mut steps = Vec::new();
    for (order, at) in (0..).zip(numbers) {
        let part = |name: &str| row_field(sent, ORDER, &at, name);
        let or_none = |name: &str| {
            let text = Some(part(name)).filter(|text| !text.is_empty());
            text.map(str::to_string)
        };
        let content = part("content");
        let role_menu = or_none("roleMenuId");
        if content.is_empty() && role_menu.is_none() {
            let why = t("dashboard.announcements_thread_sequence_empty_content_error");
            return Err(why.into_owned());
        }
        let delay = part("delayMs").parse::<f64>().ok();
        let delay = delay.filter(|delay| delay.is_finite());
        let delay = delay.unwrap_or(USUAL_DELAY).round();
        steps.push(ActiveModel {
            // Rows written together get no id of their own.
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_string()),
            order: Set(order),
            content: Set(cut(content, LONGEST)),
            name: Set(or_none("name")),
            avatar_url: Set(or_none("avatarUrl")),
            delay_ms: Set(delay.clamp(LEAST_DELAY, LONGEST_DELAY) as i32),
            role_menu_id: Set(role_menu),
        });
    }
    Ok(steps)
}
