//! The settings of the cell, which the owner of the server alone changes: who
//! is of it, who of the direction may ask for an emergency access, who hears
//! of what, and what the cell does on its own. The page counts how safe they
//! are as they are edited; here is what was saved.
use runique::chrono_tz::Tz;
use runique::prelude::*;
use std::borrow::Cow;

use crate::saved::Config;
use named_members::Identity;
use tools::{
    forms::form_choices::Choice,
    writing::translated_texts::{day, number, text, text_with},
};

/// The most members named one by one, and told of an alert, as the bot keeps them.
const MOST_NAMED: usize = 25;
const MOST_ALERTED: usize = 10;

/// What the cell may tell of, with the text that names each.
const ALERTS: [(&str, &str); 13] = [
    ("BREAK_GLASS", "wb_alert_break_glass"),
    ("EMERGENCY_READ", "wb_alert_emergency_read"),
    ("TEAM_READ", "wb_alert_team_read"),
    ("CASE_CHANGE", "wb_alert_case_change"),
    ("CONFIG_CHANGE", "wb_alert_config_change"),
    ("REPORT", "wb_alert_report"),
    ("REMINDER", "wb_alert_reminder"),
    ("MEMBERSHIP_CHANGE", "wb_alert_membership_change"),
    ("PURGE_SOON", "wb_alert_purge_soon"),
    ("UNUSUAL_ACCESS", "wb_alert_unusual_access"),
    ("DISSOLUTION", "wb_alert_dissolution"),
    ("DISTRESS", "wb_alert_distress"),
    ("SANCTION_SIGNAL", "wb_alert_sanction_signal"),
];

/// As `wb_settings` of `components/wellbeing/settings.html` takes it.
#[derive(Serialize)]
pub struct Settings<'a> {
    /// Never turned on and with nobody in it: the page goes through steps.
    is_first_setup: bool,
    steps: [Step; 5],
    checks: [Check; 8],
    enabled: bool,
    require_reason: bool,
    break_glass_approval: bool,
    report_enabled: bool,
    crisis_protocol: bool,
    sanction_signal: bool,
    distress_watch: bool,
    network_pool: bool,
    team: Vec<PickedMember<'a>>,
    directors: Vec<PickedMember<'a>>,
    alerted: Vec<PickedMember<'a>>,
    /// Who stands in for an absent referent: one member at most.
    backup: Vec<PickedMember<'a>>,
    team_roles: &'a [String],
    director_roles: &'a [String],
    roles: &'a [Choice],
    alert_channel: &'a str,
    channels: Vec<Listed<'a>>,
    alerts: Vec<Alert<'a>>,
    stale_days: i64,
    follow_up_days: i64,
    retention_months: i64,
    /// When the owner last confirmed who reads the cases.
    reviewed: String,
    review_hint: String,
    is_review_due: bool,
    alerted_label: String,
    most_named: usize,
    most_alerted: usize,
}

/// As `components/forms/picked_members.html` takes it.
#[derive(Serialize)]
struct PickedMember<'a> {
    id: &'a str,
    name: &'a str,
    avatar_url: Option<&'a str>,
}

/// A channel, as `components/forms/searchable_select.html` takes it.
#[derive(Serialize)]
struct Listed<'a> {
    id: &'a str,
    name: Cow<'a, str>,
}

#[derive(Serialize)]
struct Step {
    id: &'static str,
    label: String,
}

/// A point of care: what the page says when it is met, and when it isn't;
/// `section`: where it is set.
#[derive(Serialize)]
struct Check {
    id: &'static str,
    section: &'static str,
    ok: String,
    ko: String,
}

#[derive(Serialize)]
struct Alert<'a> {
    code: &'static str,
    label: String,
    is_on: bool,
    /// The message the bot would post, in Discord's own marks.
    shown: Option<&'a str>,
}

/// What the page reads besides the saved settings.
pub struct Around<'a> {
    /// The messages of the alerts, by code.
    pub shown: Option<&'a HashMap<String, String>>,
    pub roles: &'a [Choice],
    pub channels: &'a [Choice],
    /// The members named in the settings, as the bot knows them.
    pub named: &'a HashMap<String, Identity>,
    pub zone: &'a Tz,
    pub is_review_due: bool,
}

/// The members `ids`, by their id for who the bot doesn't know.
fn picked<'a>(ids: &'a [String], named: &'a HashMap<String, Identity>) -> Vec<PickedMember<'a>> {
    ids.iter()
        .map(|id| {
            let known = named.get(id);
            PickedMember {
                id,
                name: known.map_or(id, |member| &member.display_name),
                avatar_url: known.and_then(|member| member.avatar_url.as_deref()),
            }
        })
        .collect()
}

/// The channels, with the saved one when Discord no longer lists it: saving wouldn't
/// drop it unasked.
fn channels_with<'a>(channels: &'a [Choice], saved: Option<&'a str>) -> Vec<Listed<'a>> {
    let gone = saved.filter(|id| !channels.iter().any(|channel| channel.id == *id));
    let channels = channels.iter().map(|channel| Listed {
        id: &channel.id,
        name: Cow::Borrowed(&channel.name),
    });
    channels
        .chain(gone.map(|id| Listed {
            id,
            name: format!("# {id}").trim().to_string().into(),
        }))
        .collect()
}

fn steps() -> [Step; 5] {
    [
        ("team", "wb_set_team"),
        ("direction", "wb_set_access"),
        ("alerts", "wb_alerts_title"),
        ("reports", "wb_set_reports"),
        ("summary", "wb_setup_summary"),
    ]
    .map(|(id, label)| Step {
        id,
        label: text(label),
    })
}

/// Each with where it is set, and its two texts.
const CHECKS: [(&str, &str, &str, &str); 8] = [
    (
        "named_members",
        "team",
        "wb_check_named_ok",
        "wb_check_named_ko",
    ),
    (
        "two_keys",
        "direction",
        "wb_check_two_keys_ok",
        "wb_check_two_keys_ko",
    ),
    (
        "require_reason",
        "direction",
        "wb_check_reason_ok",
        "wb_check_reason_ko",
    ),
    (
        "alerts",
        "alerts",
        "wb_check_alerts_ok",
        "wb_check_alerts_ko",
    ),
    ("backup", "team", "wb_check_backup_ok", "wb_check_backup_ko"),
    (
        "review",
        "review",
        "wb_check_review_ok",
        "wb_check_review_ko",
    ),
    (
        "reports_noticed",
        "reports",
        "wb_check_reports_ok",
        "wb_check_reports_ko",
    ),
    (
        "distress_noticed",
        "signals",
        "wb_check_distress_ok",
        "wb_check_distress_ko",
    ),
];

fn checks() -> [Check; 8] {
    CHECKS.map(|(id, section, ok, ko)| Check {
        id,
        section,
        ok: text(ok),
        ko: text(ko),
    })
}

impl<'a> Settings<'a> {
    pub fn of(config: &'a Config, around: &Around<'a>) -> Self {
        let alerts = ALERTS.into_iter().map(|(code, label)| Alert {
            code,
            label: text(label),
            is_on: config.alert_events.iter().any(|event| event == code),
            shown: around
                .shown
                .and_then(|shown| shown.get(code))
                .map(String::as_str),
        });
        Self {
            is_first_setup: !config.enabled
                && config.team_user_ids.is_empty()
                && config.team_role_ids.is_empty(),
            steps: steps(),
            checks: checks(),
            enabled: config.enabled,
            require_reason: config.require_reason,
            break_glass_approval: config.break_glass_approval,
            report_enabled: config.report_enabled,
            crisis_protocol: config.crisis_protocol,
            sanction_signal: config.sanction_signal,
            distress_watch: config.distress_watch,
            network_pool: config.network_pool,
            team: picked(&config.team_user_ids, around.named),
            directors: picked(&config.director_user_ids, around.named),
            alerted: picked(&config.alert_user_ids, around.named),
            backup: picked(config.backup_user_id.as_slice(), around.named),
            team_roles: &config.team_role_ids,
            director_roles: &config.director_role_ids,
            roles: around.roles,
            channels: channels_with(around.channels, config.alert_channel_id.as_deref()),
            alert_channel: config.alert_channel_id.as_deref().unwrap_or_default(),
            alerts: alerts.collect(),
            stale_days: config.stale_critical_days,
            follow_up_days: config.follow_up_days,
            retention_months: config.profile_retention_months,
            reviewed: config.access_reviewed_at.map_or_else(
                || text("wb_review_never"),
                |date| text_with("wb_review_last", &[("date", &day(&date, around.zone))]),
            ),
            review_hint: text(if around.is_review_due {
                "wb_review_due_desc"
            } else {
                "wb_review_hint_ok"
            }),
            is_review_due: around.is_review_due,
            alerted_label: text_with("wb_alerts_users", &[("max", &number(MOST_ALERTED as i64))]),
            most_named: MOST_NAMED,
            most_alerted: MOST_ALERTED,
        }
    }
}
