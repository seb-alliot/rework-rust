//! An appeal in the list.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{bot_answers::Appeal, shown_detail::ShownDetail};
use tools::writing::translated_texts::{date_and_time, text, text_with};

#[derive(Serialize)]
pub(super) struct ShownAppeal {
    pub(super) id: String,
    pub(super) name: String,
    initial: String,
    avatar: Option<String>,
    meta: String,
    pub(super) status: String,
    status_tone: &'static str,
    /// Opens it, or closes it when it is open.
    href: String,
    detail: Option<ShownDetail>,
}

pub(super) fn type_label(kind: &str) -> String {
    match kind {
        "WARN" => text("ba_type_warn"),
        "KICK" => text("ba_type_kick"),
        "TIMEOUT" => text("ba_type_timeout"),
        "TEMP_BAN" => text("ba_type_temp_ban"),
        "BAN" => text("ba_type_ban"),
        "SOFTBAN" => text("ba_type_softban"),
        other => other.to_string(),
    }
}

/// The text of a status, and its tone.
pub(super) fn status_of(status: &str) -> (String, &'static str) {
    match status {
        "NEEDS_INFO" => (text("ba_status_needs_info"), "info"),
        "ACCEPTED" => (text("ba_status_accepted"), "success"),
        "DENIED" => (text("ba_status_denied"), "error"),
        "DENIED_PERMANENT" => (text("ba_status_denied_permanent"), "dark"),
        _ => (text("ba_status_pending"), "warning"),
    }
}

pub(super) fn show_appeal(
    appeal: Appeal,
    href: String,
    is_opened: bool,
    detail: Option<ShownDetail>,
    zone: &Tz,
) -> ShownAppeal {
    let mut meta = date_and_time(&appeal.created_at, zone);
    if let Some(items) = appeal.sanctions.as_ref().filter(|items| !items.is_empty()) {
        meta.push_str(" · ");
        meta.push_str(&text_with(
            "ba_contested_count",
            &[("count", &items.len().to_string())],
        ));
    }
    if let Some(reason) = &appeal.ban_reason {
        meta.push_str(" · ");
        meta.push_str(&text("ba_ban_label"));
        meta.push(' ');
        meta.push_str(reason);
    }
    let (status, status_tone) = status_of(&appeal.status);
    let initial = appeal.user_tag.as_deref().unwrap_or("?").chars().next();
    let avatar = appeal.avatar.map(|avatar| {
        format!(
            "https://cdn.discordapp.com/avatars/{}/{avatar}.png?size=64",
            appeal.user_id
        )
    });
    let tag = appeal.user_tag.filter(|tag| !tag.is_empty());
    ShownAppeal {
        href: if is_opened {
            href
        } else {
            format!("{href}{}", runique::urlencoding::encode(&appeal.id))
        },
        initial: initial.unwrap_or('?').to_uppercase().to_string(),
        avatar,
        id: appeal.id,
        name: tag.unwrap_or(appeal.user_id),
        meta,
        status,
        status_tone,
        detail,
    }
}
