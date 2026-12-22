//! The settings of the cell, which the owner of the server alone changes: who
//! is of it, who of the direction may ask for an emergency access, who hears
//! of what, and what the cell does on its own. The page counts how safe they
//! are as they are edited; here is what was saved.
use chrono_tz::Tz;
use runique::prelude::*;

use super::saved::Config;
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, Identity},
    page_links::link_to,
    translated_texts::{day, number, text, text_with},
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
pub struct Settings {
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
    team: Vec<Named>,
    directors: Vec<Named>,
    alerted: Vec<Named>,
    /// Who stands in for an absent referent: one member at most.
    backup: Vec<Named>,
    team_roles: Vec<String>,
    director_roles: Vec<String>,
    roles: Vec<Choice>,
    alert_channel: String,
    channels: Vec<Choice>,
    alerts: Vec<Alert>,
    stale_days: i64,
    follow_up_days: i64,
    retention_months: i64,
    /// When the owner last confirmed who reads the cases.
    reviewed: String,
    review_hint: String,
    is_review_due: bool,
    /// What a save says when it turns off a running cell, which waits a day.
    off_later: String,
    alerted_label: String,
    most_named: usize,
    most_alerted: usize,
    /// Where the page comes back after a save.
    back: String,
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

/// As `forms/picked_members.html` takes a member.
#[derive(Serialize)]
struct Named {
    id: String,
    name: String,
    avatar_url: Option<String>,
}

#[derive(Serialize)]
struct Alert {
    code: &'static str,
    label: String,
    is_on: bool,
    /// The message the bot would post, in Discord's own marks.
    shown: Option<String>,
}

/// What the page reads besides the saved settings.
pub struct Around<'a> {
    /// The messages of the alerts, by code.
    pub shown: HashMap<String, String>,
    pub roles: Vec<Choice>,
    pub channels: Vec<Choice>,
    /// The members named in the settings, as the bot knows them.
    pub named: &'a HashMap<String, Identity>,
    pub zone: &'a Tz,
    pub is_review_due: bool,
    pub guild_id: &'a str,
}

impl Settings {
    pub fn of(config: Config, mut around: Around<'_>) -> Self {
        let named = |ids: &[String]| -> Vec<Named> {
            ids.iter()
                .map(|id| {
                    let known = around.named.get(id);
                    Named {
                        id: id.clone(),
                        name: known
                            .map_or_else(|| id.clone(), |member| member.display_name.clone()),
                        avatar_url: known.and_then(|member| member.avatar_url.clone()),
                    }
                })
                .collect()
        };
        let step = |id, label: &str| Step {
            id,
            label: text(label),
        };
        let check = |id, section, ok: &str, ko: &str| Check {
            id,
            section,
            ok: text(ok),
            ko: text(ko),
        };
        let team = named(&config.team_user_ids);
        let directors = named(&config.director_user_ids);
        let alerted = named(&config.alert_user_ids);
        let backup = named(config.backup_user_id.as_slice());
        let alerts = ALERTS
            .into_iter()
            .map(|(code, label)| Alert {
                code,
                label: text(label),
                is_on: config.alert_events.iter().any(|event| event == code),
                shown: around.shown.remove(code),
            })
            .collect();
        Self {
            is_first_setup: !config.enabled
                && config.team_user_ids.is_empty()
                && config.team_role_ids.is_empty(),
            steps: [
                step("team", "wb_set_team"),
                step("direction", "wb_set_access"),
                step("alerts", "wb_alerts_title"),
                step("reports", "wb_set_reports"),
                step("summary", "wb_setup_summary"),
            ],
            checks: [
                check(
                    "named_members",
                    "team",
                    "wb_check_named_ok",
                    "wb_check_named_ko",
                ),
                check(
                    "two_keys",
                    "direction",
                    "wb_check_two_keys_ok",
                    "wb_check_two_keys_ko",
                ),
                check(
                    "require_reason",
                    "direction",
                    "wb_check_reason_ok",
                    "wb_check_reason_ko",
                ),
                check(
                    "alerts",
                    "alerts",
                    "wb_check_alerts_ok",
                    "wb_check_alerts_ko",
                ),
                check("backup", "team", "wb_check_backup_ok", "wb_check_backup_ko"),
                check(
                    "review",
                    "review",
                    "wb_check_review_ok",
                    "wb_check_review_ko",
                ),
                check(
                    "reports_noticed",
                    "reports",
                    "wb_check_reports_ok",
                    "wb_check_reports_ko",
                ),
                check(
                    "distress_noticed",
                    "signals",
                    "wb_check_distress_ok",
                    "wb_check_distress_ko",
                ),
            ],
            enabled: config.enabled,
            require_reason: config.require_reason,
            break_glass_approval: config.break_glass_approval,
            report_enabled: config.report_enabled,
            crisis_protocol: config.crisis_protocol,
            sanction_signal: config.sanction_signal,
            distress_watch: config.distress_watch,
            network_pool: config.network_pool,
            team,
            directors,
            alerted,
            backup,
            team_roles: config.team_role_ids,
            director_roles: config.director_role_ids,
            roles: around.roles,
            // A channel Discord no longer lists stays picked: saving wouldn't drop it unasked.
            channels: form_choices::keeping(around.channels, &[&config.alert_channel_id], "#"),
            alert_channel: config.alert_channel_id.unwrap_or_default(),
            alerts,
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
            // The page writes the date the bot answers in it.
            off_later: text_with(
                "toast_wb_dissolution_scheduled",
                &[("date", "{config.dissolutionAt}")],
            ),
            alerted_label: text_with("wb_alerts_users", &[("max", &number(MOST_ALERTED as i64))]),
            most_named: MOST_NAMED,
            most_alerted: MOST_ALERTED,
            back: format!("{}?tab=settings", link_to(around.guild_id, "/wellbeing")),
        }
    }
}
