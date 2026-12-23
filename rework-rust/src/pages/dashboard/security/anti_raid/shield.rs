//! What acts at once, above the settings of the detection: the level of Shield
//! (`ShieldCard.svelte`) and the switches of emergency.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use crate::pages::dashboard::security::settings_cards::{Config, is_on, whole, written};
use crate::pages::dashboard::shared::{
    form_choices::{Choice, channel_name},
    translated_texts::{text, text_with},
};

/// From 5, all is well, to 1, the disaster.
const LEVELS: [(i64, &str, &str); 5] = [
    (5, "🔵", "primary"),
    (4, "🟢", "success"),
    (3, "🟡", "warning"),
    (2, "🔴", "danger"),
    (1, "⚪", "neutral"),
];

#[derive(Serialize)]
pub struct Shield {
    levels: Vec<Level>,
    has_captcha: bool,
    panel: String,
    has_status: bool,
    channels: Vec<Choice>,
}

#[derive(Serialize)]
struct Level {
    body: String,
    title: String,
    name: String,
    summary: String,
    tone: &'static str,
    is_current: bool,
    confirm: String,
    confirm_label: String,
    says: String,
    partial: String,
}

impl Shield {
    pub fn of(config: &Config, channels: &[Choice]) -> Self {
        let current = whole(config, "shieldLevel").unwrap_or(5);
        let has_captcha = !written(config, "captchaChannelId").is_empty()
            && !written(config, "captchaUnverifiedRoleId").is_empty();
        let panel = written(config, "shieldPanelChannelId");
        Self {
            levels: LEVELS
                .iter()
                .map(|&(level, emoji, tone)| {
                    let number = level.to_string();
                    let with_level = |key: &str| text_with(key, &[("level", &number)]);
                    let confirm = match level {
                        1 => "shd_confirm_level1",
                        2 if has_captcha => "shd_confirm_hold",
                        2 => "shd_confirm_raid",
                        _ => "",
                    };
                    Level {
                        body: json!({ "level": level }).to_string(),
                        title: format!("{emoji} Shield {level}"),
                        name: text(&format!("shd_level{level}_name")),
                        summary: text(&format!("shd_level{level}_summary")),
                        tone,
                        is_current: level == current,
                        confirm: if confirm.is_empty() {
                            String::new()
                        } else {
                            format!("{}\n\n{}", with_level("shd_confirm_title"), text(confirm))
                        },
                        confirm_label: format!("Shield {level}"),
                        says: with_level("shc_level_applied"),
                        partial: format!(
                            "{}\n{{warnings}}",
                            with_level("shc_level_applied_partial")
                        ),
                    }
                })
                .collect(),
            has_captcha,
            panel: if panel.is_empty() {
                text("shd_panel_desc")
            } else {
                text_with(
                    "shd_panel_published",
                    &[("channel", &channel_name(&panel, channels))],
                )
            },
            has_status: !written(config, "shieldStatusChannelId").is_empty(),
            channels: channels.to_vec(),
        }
    }
}

/// The switches of emergency, and what waits.
#[derive(Serialize)]
pub struct Emergency {
    controls: Vec<Control>,
    stats: Vec<Stat>,
}

#[derive(Serialize)]
struct Control {
    address: &'static str,
    label: String,
    is_active: bool,
    help: String,
    body: String,
    confirm: String,
    says: String,
}

#[derive(Serialize)]
struct Stat {
    value: i64,
    label: String,
}

/// Counted by `/raid-protection`.
pub struct Waiting {
    pub reports: i64,
    pub invites: i64,
    pub scam_images: i64,
}

impl Emergency {
    pub fn of(config: &Config, waiting: Waiting) -> Self {
        let raid = is_on(config, "raidModeActive");
        let minutes = whole(config, "antiRaidAutoDisableMinutes")
            .map_or_else(|| "?".to_string(), |minutes| minutes.to_string());
        let raid_help = if !raid {
            text("arx_raid_inactive")
        } else if is_on(config, "raidModeManual") {
            text("arx_raid_active_manual")
        } else {
            text_with("arx_raid_active_auto", &[("minutes", &minutes)])
        };
        let join = is_on(config, "joinLockEnabled");
        let dm = is_on(config, "dmLockEnabled");
        let invite = is_on(config, "inviteEmergencyEnabled");
        let help = |active: bool, on: &str, off: &str| text(if active { on } else { off });
        Self {
            controls: vec![
                Control::of(
                    "raidmode",
                    "arx_raid_mode",
                    raid,
                    raid_help,
                    "arx_raid_confirm",
                ),
                Control::of(
                    "joinlock",
                    "arx_join_lock",
                    join,
                    help(join, "arx_join_lock_on", "arx_join_lock_off"),
                    "arx_join_lock_confirm",
                ),
                Control::of(
                    "dmlock",
                    "arx_dm_lock",
                    dm,
                    help(dm, "arx_dm_lock_on", "arx_dm_lock_off"),
                    "",
                ),
                Control::of(
                    "invite-emergency",
                    "arx_invite_emergency",
                    invite,
                    help(
                        invite,
                        "arx_invite_emergency_on",
                        "arx_invite_emergency_off",
                    ),
                    "arx_invite_emergency_confirm",
                ),
            ],
            stats: vec![
                Stat {
                    value: waiting.reports,
                    label: text("arx_stat_pending_reports"),
                },
                Stat {
                    value: waiting.invites,
                    label: text("arx_stat_pending_invites"),
                },
                Stat {
                    value: waiting.scam_images,
                    label: text("arx_stat_scam_hashes"),
                },
            ],
        }
    }
}

impl Control {
    /// `confirm`: what to ask before turning it on.
    fn of(
        address: &'static str,
        label: &str,
        is_active: bool,
        help: String,
        confirm: &str,
    ) -> Self {
        let label = text(label);
        Self {
            address,
            body: json!({ "active": !is_active }).to_string(),
            confirm: if is_active || confirm.is_empty() {
                String::new()
            } else {
                format!(
                    "{}\n\n{}",
                    text("arx_emergency_confirm_title"),
                    text(confirm)
                )
            },
            says: text_with(
                if is_active {
                    "arx_control_off"
                } else {
                    "arx_control_on"
                },
                &[("label", &label)],
            ),
            label,
            is_active,
            help,
        }
    }
}
