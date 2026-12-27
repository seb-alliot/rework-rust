//! The settings of the thread opened for a newcomer, and the embed of its menu: a part
//! of `WelcomeThread`.
use runique::prelude::*;

use super::as_written;
use entities_servers::welcome_thread_config::ActiveModel;
use form_shared::settings_parts::{ON, field_text, toggle};

const TOGGLES: [&str; 4] = [
    "enabled",
    "typingEnabled",
    "inactivityDeleteEnabled",
    "menuEnabled",
];
const TEXTS: [&str; 14] = [
    "channelId",
    "threadNameTemplate",
    "threadMode",
    "autoArchiveMinutes",
    "inactivityDeleteHours",
    "webhookName",
    "webhookAvatarUrl",
    "menuStyle",
    "menuPlaceholder",
    "embedTitle",
    "embedDescription",
    "embedColor",
    "embedImageUrl",
    "embedThumbnailUrl",
];
const MODES: [&str; 2] = ["public", "private"];
const MENU_STYLES: [&str; 2] = ["buttons", "select"];
/// How long Discord keeps a quiet thread open, in minutes.
const ARCHIVES: [i32; 4] = [60, 1440, 4320, 10080];
const USUAL_IDLE_HOURS: f64 = 48.0;
/// As the bot bounds it.
const LONGEST_IDLE_HOURS: f64 = 720.0;

// Drawn by the page: its lists keep what is saved, even gone from Discord.
pub(super) fn register(form: &mut Forms) {
    for name in TOGGLES {
        toggle(form, name);
    }
    for name in TEXTS {
        form.field(&TextField::plaintext(name));
    }
}

/// The row of the server `guild_id`; `None` for a choice the page doesn't offer.
pub(super) fn row(form: &Forms, guild_id: &str) -> Option<ActiveModel> {
    let is_on = |name: &str| Set(field_text(form, name) == ON);
    let written = |name: &str| Set(as_written(form, name));
    let or_none = |name: &str| {
        let text = Some(field_text(form, name)).filter(|text| !text.is_empty());
        Set(text.map(str::to_string))
    };
    let picked = |name: &str, offered: &[&str]| {
        let value = field_text(form, name);
        offered.contains(&value).then(|| Set(value.to_string()))
    };
    let archive = field_text(form, "autoArchiveMinutes").parse::<i32>().ok();
    let archive = archive.filter(|minutes| ARCHIVES.contains(minutes))?;
    Some(ActiveModel {
        guild_id: Set(guild_id.to_string()),
        enabled: is_on("enabled"),
        channel_id: or_none("channelId"),
        thread_name_template: written("threadNameTemplate"),
        thread_mode: picked("threadMode", &MODES)?,
        auto_archive_minutes: Set(archive),
        typing_enabled: is_on("typingEnabled"),
        inactivity_delete_enabled: is_on("inactivityDeleteEnabled"),
        inactivity_delete_hours: Set(idle_hours(form)),
        webhook_name: written("webhookName"),
        webhook_avatar_url: or_none("webhookAvatarUrl"),
        menu_enabled: is_on("menuEnabled"),
        menu_style: picked("menuStyle", &MENU_STYLES)?,
        menu_placeholder: written("menuPlaceholder"),
        embed_title: written("embedTitle"),
        embed_description: written("embedDescription"),
        embed_color: written("embedColor"),
        embed_image_url: or_none("embedImageUrl"),
        embed_thumbnail_url: or_none("embedThumbnailUrl"),
    })
}

/// The field takes any number: it is brought back within what the bot accepts.
fn idle_hours(form: &Forms) -> i32 {
    let hours = field_text(form, "inactivityDeleteHours").parse::<f64>();
    let hours = hours
        .ok()
        .filter(|hours| hours.is_finite() && *hours != 0.0)
        .unwrap_or(USUAL_IDLE_HOURS);
    hours.round().clamp(1.0, LONGEST_IDLE_HOURS) as i32
}
