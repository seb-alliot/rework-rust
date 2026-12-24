//! The settings of the public form.
use runique::prelude::*;

use super::{
    ShownStat,
    bot_answers::{Config, ModeratorStat, StaffServer},
    format_rate,
    shown_appeal::type_label,
};
use pages_core::dashboard::shared::{
    forms::form_choices::Choice,
    writing::translated_texts::{text, text_with},
};

/// The types that may be contested, in the bot's order.
const SANCTION_TYPES: [&str; 6] = ["WARN", "TIMEOUT", "KICK", "SOFTBAN", "TEMP_BAN", "BAN"];

#[derive(Serialize)]
pub(super) struct ShownConfig {
    enabled: bool,
    enable_desc: String,
    dm_on_ban_desc: String,
    form_id: String,
    pub(super) forms: Vec<Choice>,
    staff_channel: String,
    invite_channel: String,
    channels: Vec<Choice>,
    staff_channels: Vec<Choice>,
    staff_server: String,
    dm_on_ban: bool,
    verification: bool,
    level: String,
    saves_ip: bool,
    saves_device: bool,
    cooldown: i64,
    cooldown_label: String,
    types: Vec<ShownType>,
    max_sanctions: i64,
    window: Option<i64>,
    dm_on_sanction: bool,
    excludes_moderator: bool,
    notifies_moderator: bool,
    pub(super) stats: Vec<ShownStat>,
    welcome: String,
    accepted: String,
    denied: String,
    accepted_placeholder: String,
    denied_placeholder: String,
    cooldown_one: String,
    cooldown_other: String,
}

#[derive(Serialize)]
struct ShownType {
    kind: &'static str,
    label: String,
    on: bool,
    cooldown: Option<i64>,
    form: String,
}

pub(super) fn show_config(
    config: Config,
    forms: Vec<Choice>,
    channels: Vec<Choice>,
    staff: Option<StaffServer>,
    stats: Vec<ModeratorStat>,
) -> ShownConfig {
    let public = "{url}".to_string();
    let types: Vec<String> = if config.appealable_types.is_empty() {
        vec!["BAN".to_string()]
    } else {
        config.appealable_types.clone()
    };
    let cooldowns = config.cooldown_by_type.clone().unwrap_or_default();
    let forms_by_type = config.form_id_by_type.clone().unwrap_or_default();
    let staff_server = staff
        .as_ref()
        .and_then(|staff| staff.staff_guild_name.clone());
    ShownConfig {
        enabled: config.enabled,
        enable_desc: text_with("ba_enable_desc", &[("url", &public)]),
        dm_on_ban_desc: text_with("ba_dm_on_ban_desc", &[("url", &public)]),
        form_id: config.form_id.unwrap_or_default(),
        staff_channel: config.staff_channel_id.unwrap_or_default(),
        invite_channel: config.invite_channel_id.unwrap_or_default(),
        channels: channels
            .into_iter()
            .map(|channel| Choice {
                name: format!("# {}", channel.name.trim_start_matches('#')),
                ..channel
            })
            .collect(),
        staff_channels: staff
            .map(|staff| staff.channels)
            .unwrap_or_default()
            .into_iter()
            .map(|channel| Choice {
                name: format!("# {}", channel.name),
                ..channel
            })
            .collect(),
        staff_server: match staff_server {
            Some(name) => text_with("ba_linked_staff_server_named", &[("name", &name)]),
            None => text("ba_linked_staff_server"),
        },
        dm_on_ban: config.notify_on_ban_dm,
        verification: config.appeal_verification,
        level: config
            .appeal_verification_level
            .unwrap_or_else(|| "HIGH".to_string()),
        saves_ip: config.appeal_save_ip,
        saves_device: config.appeal_save_device,
        cooldown: config.cooldown_days,
        cooldown_label: text_with(
            if config.cooldown_days > 1 {
                "ba_cooldown_other"
            } else {
                "ba_cooldown_one"
            },
            &[("days", &config.cooldown_days.to_string())],
        ),
        types: SANCTION_TYPES
            .iter()
            .map(|kind| ShownType {
                kind,
                label: type_label(kind),
                on: types.iter().any(|on| on == kind),
                cooldown: cooldowns.get(*kind).copied(),
                form: forms_by_type.get(*kind).cloned().unwrap_or_default(),
            })
            .collect(),
        max_sanctions: config.max_sanctions_per_appeal.unwrap_or(3),
        window: config.appeal_window_days,
        dm_on_sanction: config.notify_on_sanction_dm,
        excludes_moderator: config.exclude_issuing_moderator,
        notifies_moderator: config.notify_issuing_moderator,
        stats: stats
            .into_iter()
            .map(|stat| ShownStat {
                name: stat
                    .moderator_tag
                    .filter(|tag| !tag.is_empty())
                    .unwrap_or(stat.moderator_user_id),
                row: text_with(
                    "ba_mod_stats_row",
                    &[
                        ("contested", &stat.contested.to_string()),
                        ("overturned", &stat.overturned.to_string()),
                        ("rate", &format_rate(stat.overturn_rate)),
                    ],
                ),
            })
            .collect(),
        welcome: config.welcome_text.unwrap_or_default(),
        accepted: config.accept_message.unwrap_or_default(),
        denied: config.deny_message.unwrap_or_default(),
        accepted_placeholder: text_with(
            "ba_dm_accepted_placeholder",
            &[("server", "{server}"), ("invite", "{invite}")],
        ),
        denied_placeholder: text_with(
            "ba_dm_denied_placeholder",
            &[("server", "{server}"), ("reason", "{reason}")],
        ),
        cooldown_one: text("ba_cooldown_one"),
        cooldown_other: text("ba_cooldown_other"),
        forms,
    }
}
