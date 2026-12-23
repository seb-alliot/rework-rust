//! The sign-in with Discord that finds the members with two accounts.
use runique::prelude::*;

use super::arrival::Lists;
use crate::guild::members::security_verification;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    form_choices::{Choice, SelectOption, keeping},
    member_visit::Visit,
    translated_texts::{text, text_with},
};

const LEVELS: [(&str, &str); 4] = [
    ("LINK", "da_level_link"),
    ("LOW", "da_level_low"),
    ("MEDIUM", "da_level_medium"),
    ("HIGH", "da_level_high"),
];

/// `/verification`: a module of its own, off until it is first turned on here,
/// and whose route closes with it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    verification_enabled: bool,
    verification_mode: String,
    verification_action: String,
    verification_channel_id: Option<String>,
    verification_fallback_channel_id: Option<String>,
    verification_role_id: Option<String>,
    verification_log_channel_id: Option<String>,
    verification_embed_title: Option<String>,
    verification_embed_desc: Option<String>,
    verification_embed_color: Option<String>,
    verification_on_join: bool,
    verification_save_ip: bool,
    verification_save_device: bool,
    verification_level_command: String,
    verification_level_join: String,
    #[serde(flatten)]
    warns: SavedWarns,
}

/// What the warns trigger, shown by Security > Multi-accounts only.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SavedWarns {
    verification_warn_threshold: Option<i64>,
    verification_warn_auto_mode: String,
    verification_warn_reason: Option<String>,
    warn_auto_archive_days: Option<i64>,
    count_archived_in_warn_score: bool,
    warn_weighting_enabled: bool,
    automod_warn_weight: i64,
    warn_decay_days: Option<i64>,
    word_stats_enabled: bool,
    ban_hygiene_enabled: bool,
}

impl Default for SavedWarns {
    fn default() -> Self {
        Self {
            verification_warn_threshold: None,
            verification_warn_auto_mode: "FULL_AUTO".to_string(),
            verification_warn_reason: None,
            warn_auto_archive_days: None,
            count_archived_in_warn_score: false,
            warn_weighting_enabled: false,
            automod_warn_weight: 1,
            warn_decay_days: None,
            word_stats_enabled: false,
            ban_hygiene_enabled: true,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            verification_enabled: false,
            verification_mode: "EMBED".to_string(),
            verification_action: "NOTIFY_STAFF".to_string(),
            verification_channel_id: None,
            verification_fallback_channel_id: None,
            verification_role_id: None,
            verification_log_channel_id: None,
            verification_embed_title: None,
            verification_embed_desc: None,
            verification_embed_color: None,
            verification_on_join: true,
            verification_save_ip: true,
            verification_save_device: true,
            verification_level_command: "HIGH".to_string(),
            verification_level_join: "HIGH".to_string(),
            warns: SavedWarns::default(),
        }
    }
}

/// As `components/regulation/identity.html` takes it.
#[derive(Serialize)]
pub struct Identity {
    is_on: bool,
    /// Whether its module runs, apart from its own switch.
    is_module_on: bool,
    modes: Vec<SelectOption>,
    actions: Vec<SelectOption>,
    command_levels: Vec<SelectOption>,
    join_levels: Vec<SelectOption>,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    channel_id: String,
    fallback_channel_id: String,
    log_channel_id: String,
    role_id: String,
    title: String,
    description: String,
    color: String,
    checks_newcomers: bool,
    keeps_ip: bool,
    keeps_device: bool,
    /// `None` on the page of the rules, which doesn't show them.
    warns: Option<Warns>,
}

/// As `components/regulation/identity.html` takes them.
#[derive(Serialize)]
struct Warns {
    threshold: Option<i64>,
    modes: Vec<SelectOption>,
    reason: String,
    /// What the threshold leads to, as the page opens.
    mode_note: String,
    archive_days: Option<i64>,
    counts_archived: bool,
    weighs: bool,
    weights: Vec<SelectOption>,
    decay_days: Option<i64>,
    weight_note: String,
    word_stats: bool,
    ban_hygiene: bool,
}

impl Warns {
    fn of(saved: SavedWarns) -> Self {
        let threshold = saved
            .verification_warn_threshold
            .filter(|threshold| *threshold > 0);
        let decay_days = saved.warn_decay_days.filter(|days| *days > 0);
        let mode_note = match threshold {
            None => String::new(),
            Some(n) if saved.verification_warn_auto_mode == "FULL_AUTO" => format!(
                "{} {}{} {}.",
                text("da_in_mode"),
                text("da_full_auto"),
                text("da_full_auto_desc_1"),
                text_with(
                    if n > 1 {
                        "da_warn_other"
                    } else {
                        "da_warn_one"
                    },
                    &[("n", &n.to_string())]
                )
            ),
            Some(_) => format!(
                "{} {}{}",
                text("da_in_mode"),
                text("da_notify_staff_mode"),
                text("da_full_auto_desc_2")
            ),
        };
        let needed = threshold.map_or_else(
            || text("da_threshold_configure"),
            |n| {
                text_with(
                    "da_threshold_needed",
                    &[
                        ("light", &n.to_string()),
                        ("severe", &((n + 2) / 3).to_string()),
                    ],
                )
            },
        );
        let decay = decay_days
            .map(|days| text_with("da_threshold_decay", &[("days", &days.to_string())]))
            .unwrap_or_default();
        let weight = saved.automod_warn_weight.to_string();
        Self {
            threshold,
            modes: [
                ("FULL_AUTO", "da_mode_full_auto_opt"),
                ("NOTIFY_STAFF", "da_mode_notify_opt"),
            ]
            .iter()
            .map(|(value, name)| {
                SelectOption::of(value, name, *value == saved.verification_warn_auto_mode)
            })
            .collect(),
            reason: saved
                .verification_warn_reason
                .unwrap_or_else(|| text("da_default_warn_reason")),
            mode_note,
            archive_days: saved.warn_auto_archive_days.filter(|days| *days > 0),
            counts_archived: saved.count_archived_in_warn_score,
            weighs: saved.warn_weighting_enabled,
            weights: [
                ("0", "da_automod_warn_weight_0"),
                ("1", "aegis_weight_1"),
                ("2", "aegis_weight_2"),
                ("3", "aegis_weight_3"),
            ]
            .iter()
            .map(|(value, name)| SelectOption::of(value, name, *value == weight))
            .collect(),
            decay_days,
            weight_note: format!(
                "{} {}, {needed}{decay}. {}",
                text("da_threshold_hint"),
                threshold.map_or_else(|| "-".to_string(), |n| n.to_string()),
                text("da_existing_warns_hint")
            ),
            word_stats: saved.word_stats_enabled,
            ban_hygiene: saved.ban_hygiene_enabled,
        }
    }
}

impl Identity {
    /// `with_warns`: with what the warns trigger, as Security > Multi-accounts
    /// shows it.
    pub async fn ask(visit: &Visit, lists: &Lists, with_warns: bool) -> Self {
        let answer = read_answer::<Settings>(security_verification::read(
            visit.engine(),
            visit.member.clone(),
        ))
        .await;
        let is_module_on = answer.is_some();
        let saved = answer.unwrap_or_default();
        let options = |list: &[(&str, &str)], picked: &str| -> Vec<SelectOption> {
            list.iter()
                .map(|(value, name)| SelectOption::of(value, name, *value == picked))
                .collect()
        };
        Self {
            is_on: saved.verification_enabled,
            is_module_on,
            modes: options(
                &[("DM", "da_mode_dm"), ("EMBED", "da_embed_button")],
                &saved.verification_mode,
            ),
            actions: options(
                &[
                    ("NOTIFY_STAFF", "da_notify_staff"),
                    ("AUTO_LINK", "da_auto_link"),
                ],
                &saved.verification_action,
            ),
            command_levels: options(&LEVELS, &saved.verification_level_command),
            join_levels: options(&LEVELS, &saved.verification_level_join),
            channels: keeping(
                lists.channels.clone(),
                &[
                    &saved.verification_channel_id,
                    &saved.verification_fallback_channel_id,
                    &saved.verification_log_channel_id,
                ],
                "#",
            ),
            roles: keeping(lists.roles.clone(), &[&saved.verification_role_id], "@"),
            channel_id: saved.verification_channel_id.unwrap_or_default(),
            fallback_channel_id: saved.verification_fallback_channel_id.unwrap_or_default(),
            log_channel_id: saved.verification_log_channel_id.unwrap_or_default(),
            role_id: saved.verification_role_id.unwrap_or_default(),
            title: saved
                .verification_embed_title
                .unwrap_or_else(|| text("da_default_embed_title")),
            description: saved.verification_embed_desc.unwrap_or_default(),
            color: saved
                .verification_embed_color
                .unwrap_or_else(|| "#5865F2".to_string()),
            checks_newcomers: saved.verification_on_join,
            keeps_ip: saved.verification_save_ip,
            keeps_device: saved.verification_save_device,
            warns: with_warns.then(|| Warns::of(saved.warns)),
        }
    }

    pub fn is_on(&self) -> bool {
        self.is_on
    }
}
