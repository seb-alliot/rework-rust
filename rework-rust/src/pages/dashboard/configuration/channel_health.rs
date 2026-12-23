//! `/dashboard/{guild_id}/channel-health`: the channels that overflow and those
//! that fade. The channels are only analysed when the member asks (`?run=1`).
use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use crate::common::response::Failure;
use crate::guild::access::Own;
use crate::guild::channels::{channel_analysis, channel_health};
use crate::pages::dashboard::shared::route_answers::{read_answer, read_long_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, SelectOption, keeping},
        measures::PageTab,
        member_visit::Visit,
        page_links::{channel_sheet, link_to},
        translated_texts::{Texts, day, decimal, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/channel_health.html";
const PATH: &str = "/channel-health";
const MODULE: &str = "channel_health";

const TEXTS: &[&str] = &[
    "ch_presets_active",
    "ch_presets_module_off",
    "ch_presets_recommended",
    "ch_presets_scope_note",
    "channel_health_open_details",
    "ch_presets_tile_dead",
    "ch_presets_tile_overload",
    "ch_presets_tile_period",
    "ch_presets_tile_underused",
    "ch_presets_title",
    "channel_health_action_archive",
    "channel_health_action_split",
    "channel_health_alert_apply",
    "channel_health_alert_dismiss",
    "channel_health_all_channels_heading",
    "channel_health_config_heading",
    "channel_health_enable_monitor_btn",
    "channel_health_err_analysis",
    "channel_health_err_load",
    "channel_health_field_archive_mode",
    "channel_health_field_dead_msg_week",
    "channel_health_field_digest_day",
    "channel_health_field_digest_enabled",
    "channel_health_field_enabled",
    "channel_health_field_excluded_channels",
    "channel_health_field_excluded_channels_help",
    "channel_health_field_overload_msg_hour",
    "channel_health_field_overload_unique_users",
    "channel_health_field_period",
    "channel_health_field_split_mode",
    "channel_health_field_underused_msg_day",
    "channel_health_field_underused_unique_users",
    "channel_health_history_heading",
    "channel_health_init_config_btn",
    "channel_health_monitor_disabled_desc",
    "channel_health_monitor_disabled_title",
    "channel_health_no_alerts_desc",
    "channel_health_no_alerts_title",
    "channel_health_no_analysis_desc",
    "channel_health_no_analysis_title",
    "channel_health_not_configured_desc",
    "channel_health_page_desc",
    "channel_health_page_title",
    "channel_health_run_analysis_btn",
    "channel_health_section_digest",
    "channel_health_section_excluded",
    "channel_health_section_overload",
    "channel_health_section_underuse",
    "channel_health_th_actions",
    "channel_health_th_channel",
    "channel_health_th_confidence",
    "channel_health_th_date",
    "channel_health_th_msg_day",
    "channel_health_th_status",
    "channel_health_th_total_msgs",
    "channel_health_th_trend",
    "channel_health_th_type",
    "channel_health_th_users",
    "common_save",
    "health_presets_desc",
    "mc_apply",
    "mp_module_off_title",
    "nav_modules",
];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Presets,
    Overview,
    Alerts,
    Config,
}

impl Tab {
    const ALL: [(Self, &str, &str, &str); 4] = [
        (
            Self::Presets,
            "",
            "channel_health_tab_presets",
            "sliders-horizontal",
        ),
        (
            Self::Overview,
            "overview",
            "channel_health_tab_overview",
            "pie-chart",
        ),
        (Self::Alerts, "alerts", "channel_health_tab_alerts", "bell"),
        (
            Self::Config,
            "config",
            "channel_health_tab_config",
            "settings",
        ),
    ];

    fn path(self) -> String {
        let (_, name, ..) = Self::ALL[self as usize];
        format!("{PATH}/{name}").trim_end_matches('/').to_string()
    }
}

/// What a preset sets, always together. `overload_msg_per_hour` is compared by
/// the bot to a day's messages, whatever its name says.
#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Limits {
    analysis_period_days: i32,
    overload_msg_per_hour: i32,
    overload_unique_users: i32,
    underused_msg_per_day: i32,
    underused_unique_users: i32,
    dead_msg_per_week: i32,
}

struct Preset {
    id: &'static str,
    icon: &'static str,
    name: &'static str,
    description: &'static str,
    limits: Limits,
}

/// The one advised, and where a server starts.
const BALANCED: Preset = Preset {
    id: "balanced",
    icon: "star",
    name: "ch_preset_balanced_name",
    description: "ch_preset_balanced_desc",
    limits: Limits {
        analysis_period_days: 14,
        overload_msg_per_hour: 120,
        overload_unique_users: 80,
        underused_msg_per_day: 5,
        underused_unique_users: 3,
        dead_msg_per_week: 2,
    },
};

const PRESETS: [Preset; 3] = [
    Preset {
        id: "lenient",
        icon: "moon",
        name: "ch_preset_lenient_name",
        description: "ch_preset_lenient_desc",
        limits: Limits {
            analysis_period_days: 30,
            overload_msg_per_hour: 200,
            overload_unique_users: 120,
            underused_msg_per_day: 2,
            underused_unique_users: 2,
            dead_msg_per_week: 1,
        },
    },
    BALANCED,
    Preset {
        id: "strict",
        icon: "alert-triangle",
        name: "ch_preset_strict_name",
        description: "ch_preset_strict_desc",
        limits: Limits {
            analysis_period_days: 7,
            overload_msg_per_hour: 60,
            overload_unique_users: 40,
            underused_msg_per_day: 10,
            underused_unique_users: 5,
            dead_msg_per_week: 5,
        },
    },
];

/// The states of a channel: their name in the answer, their text, icon and tone.
const STATES: [(&str, &str, &str, &str); 4] = [
    (
        "HEALTHY",
        "channel_health_status_healthy",
        "check-circle",
        "success",
    ),
    (
        "OVERLOADED",
        "channel_health_status_overloaded",
        "alert-triangle",
        "danger",
    ),
    (
        "UNDERUSED",
        "channel_health_status_underused",
        "alert-circle",
        "warning",
    ),
    ("DEAD", "channel_health_status_dead", "x-circle", "neutral"),
];

const ALERTS: [(&str, &str); 5] = [
    ("SPLIT_SUGGESTED", "channel_health_alert_split_suggested"),
    ("SPLIT_AUTO", "channel_health_alert_split_auto"),
    (
        "ARCHIVE_SUGGESTED",
        "channel_health_alert_archive_suggested",
    ),
    ("ARCHIVE_AUTO", "channel_health_alert_archive_auto"),
    ("MERGE_SUGGESTED", "channel_health_alert_merge_suggested"),
];

const OUTCOMES: [(&str, &str, &str); 4] = [
    ("PENDING", "channel_health_alert_status_pending", "warning"),
    ("APPLIED", "channel_health_alert_status_applied", "success"),
    (
        "DISMISSED",
        "channel_health_alert_status_dismissed",
        "neutral",
    ),
    ("EXPIRED", "channel_health_alert_status_expired", "neutral"),
];

const MODES: [(&str, &str); 2] = [
    ("NOTIFY", "channel_health_mode_notify_only"),
    ("AUTO", "channel_health_mode_auto"),
];

/// From Sunday, `0` in the bot's settings.
const DAYS: [&str; 7] = [
    "channel_health_day_sunday",
    "channel_health_day_monday",
    "channel_health_day_tuesday",
    "channel_health_day_wednesday",
    "channel_health_day_thursday",
    "channel_health_day_friday",
    "channel_health_day_saturday",
];

#[derive(Default, Deserialize)]
pub struct AskedTab {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    run: Option<String>,
}

/// `/channel-health`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    config: Option<Settings>,
    pending_alerts: Vec<Alert>,
    history: Vec<Alert>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    enabled: bool,
    split_mode: String,
    archive_mode: String,
    weekly_digest_enabled: bool,
    weekly_digest_day: usize,
    #[serde(default)]
    excluded_channel_ids: Vec<String>,
    #[serde(flatten)]
    limits: Limits,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Alert {
    id: String,
    channel_id: String,
    channel_name: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    status: String,
    reason: Option<String>,
    confidence: f64,
    avg_msg_per_day: Option<f64>,
    unique_users_avg: Option<f64>,
    analysis_period: i64,
    created_at: DateTime<Utc>,
}

/// `/channel-health/analyse`, as the bot answers it.
#[derive(Deserialize)]
struct Analysis {
    channels: Vec<Measured>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Measured {
    channel_id: String,
    channel_name: String,
    status: String,
    avg_msg_per_day: f64,
    unique_users_avg: f64,
    total_messages: i64,
    trend: String,
    /// `None` when a limit set to zero leaves none to give.
    confidence: Option<f64>,
}

/// What `pages/dashboard/configuration/channel_health.html` shows: the tab that isn't `None`.
#[derive(Serialize)]
struct HealthPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    api: String,
    /// The address that starts an analysis.
    analyse: String,
    is_answered: bool,
    presets: Option<Presets>,
    overview: Option<Overview>,
    alerts: Option<Alerts>,
    form: Option<Form>,
    text: Texts,
}

#[derive(Serialize)]
struct Presets {
    is_on: bool,
    cards: Vec<Card>,
}

#[derive(Serialize)]
struct Card {
    icon: &'static str,
    name: String,
    description: String,
    is_current: bool,
    is_advised: bool,
    tiles: Option<Tiles>,
    /// What the bot saves; `None` for the server's own limits.
    body: Option<Limits>,
    detail: String,
}

#[derive(Serialize)]
struct Tiles {
    period: String,
    overload: String,
    underused: String,
    dead: String,
    users: String,
}

#[derive(Serialize)]
struct Overview {
    is_on: bool,
    config: String,
    has_failed: bool,
    counts: Vec<Count>,
    channels: Option<Vec<Channel>>,
}

#[derive(Serialize)]
struct Count {
    label: String,
    icon: &'static str,
    tone: &'static str,
    count: String,
}

#[derive(Serialize)]
struct Channel {
    id: String,
    name: String,
    sheet: Option<String>,
    state: String,
    tone: &'static str,
    a_day: String,
    users: String,
    messages: String,
    trend: &'static str,
    confidence: String,
    may_split: bool,
    may_archive: bool,
}

#[derive(Serialize)]
struct Alerts {
    title: String,
    pending: Vec<Raised>,
    history: Vec<Raised>,
}

#[derive(Serialize)]
struct Raised {
    id: String,
    channel: String,
    sheet: Option<String>,
    kind: String,
    reason: Option<String>,
    confidence: String,
    facts: Vec<String>,
    status: String,
    tone: &'static str,
    date: String,
}

#[derive(Serialize)]
struct Form {
    /// Never saved: the fields are those of the advised preset.
    is_new: bool,
    enabled: bool,
    limits: Limits,
    split_modes: Vec<SelectOption>,
    archive_modes: Vec<SelectOption>,
    channels: Vec<Choice>,
    excluded: Vec<String>,
    has_digest: bool,
    days: Vec<SelectOption>,
}

pub async fn channel_health(
    Extension(engine): Extension<AEngine>,
    tab: Result<Path<AskedTab>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let tab = tab.ok().and_then(|Path(AskedTab { tab })| tab);
    let Some((tab, ..)) = Tab::ALL
        .into_iter()
        .find(|(_, name, ..)| tab.as_deref().unwrap_or_default() == *name)
    else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Query(asked) = asked.unwrap_or_default();
    let runs = tab == Tab::Overview && asked.run.is_some();
    let (shell, answer, zone, channels, analysis) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(channel_health::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        visit.timezone(&engine),
        async {
            if tab == Tab::Config {
                form_choices::writable_channels(&visit)
                    .await
                    .unwrap_or_default()
            } else {
                Vec::new()
            }
        },
        async {
            if runs {
                let member = Own(visit.member.clone());
                read_long_answer::<Analysis>(channel_analysis::read(visit.engine(), member)).await
            } else {
                None
            }
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let mut page = HealthPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, _, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, &each.path()),
                active: each == tab,
            })
            .collect(),
        api: format!("/api/dashboard/guilds/{id}{PATH}"),
        analyse: link_to(id, &format!("{}?run=1", Tab::Overview.path())),
        is_answered: answer.is_some(),
        presets: None,
        overview: None,
        alerts: None,
        form: None,
        text: texts(TEXTS),
    };
    if let Some(answer) = answer {
        let config = link_to(id, &Tab::Config.path());
        match tab {
            Tab::Presets => page.presets = Some(Presets::of(answer.config.as_ref(), &config)),
            Tab::Overview => {
                page.overview = Some(Overview {
                    is_on: answer.config.is_some_and(|config| config.enabled),
                    config,
                    has_failed: runs && analysis.is_none(),
                    counts: analysis.as_ref().map(Analysis::counts).unwrap_or_default(),
                    channels: analysis.map(|analysis| {
                        let channels = analysis.channels.into_iter();
                        channels.map(|channel| channel.shown(id)).collect()
                    }),
                });
            }
            Tab::Alerts => {
                let shown = |alerts: Vec<Alert>| -> Vec<_> {
                    alerts
                        .into_iter()
                        .map(|alert| alert.shown(id, &zone))
                        .collect()
                };
                page.alerts = Some(Alerts {
                    title: text_with(
                        "channel_health_pending_alerts_heading",
                        &[("count", &answer.pending_alerts.len().to_string())],
                    ),
                    pending: shown(answer.pending_alerts),
                    history: shown(answer.history),
                });
            }
            Tab::Config => page.form = Some(Form::of(answer.config, channels)),
        }
    }
    Ok(visit.show(TEMPLATE, &shell, MODULE, &page).await)
}

impl Presets {
    fn of(saved: Option<&Settings>, config: &str) -> Self {
        let current = saved.map(|saved| saved.limits);
        let is_own = current.filter(|current| PRESETS.iter().all(|p| p.limits != *current));
        let mut cards: Vec<_> = PRESETS
            .iter()
            .map(|preset| Card {
                icon: preset.icon,
                name: text(preset.name),
                description: text(preset.description),
                is_current: current == Some(preset.limits),
                is_advised: preset.id == BALANCED.id,
                tiles: Some(Tiles::of(preset.limits)),
                body: Some(preset.limits),
                detail: String::new(),
            })
            .collect();
        cards.push(Card {
            icon: "settings",
            name: text("ch_preset_custom_name"),
            description: text("ch_preset_custom_desc"),
            is_current: is_own.is_some(),
            is_advised: false,
            tiles: is_own.map(Tiles::of),
            body: None,
            detail: config.to_string(),
        });
        Self {
            is_on: saved.is_none_or(|saved| saved.enabled),
            cards,
        }
    }
}

impl Tiles {
    fn of(limits: Limits) -> Self {
        let count = |name: &str, count: i32| text_with(name, &[("count", &number(count.into()))]);
        Self {
            period: text_with(
                "ch_presets_days",
                &[("days", &limits.analysis_period_days.to_string())],
            ),
            overload: count("ch_presets_msg_per_day", limits.overload_msg_per_hour),
            underused: count("ch_presets_msg_per_day", limits.underused_msg_per_day),
            dead: count("ch_presets_msg_per_week", limits.dead_msg_per_week),
            users: text_with(
                "ch_presets_users_note",
                &[
                    ("overload", &limits.overload_unique_users.to_string()),
                    ("underused", &limits.underused_unique_users.to_string()),
                ],
            ),
        }
    }
}

impl Analysis {
    fn counts(&self) -> Vec<Count> {
        STATES
            .into_iter()
            .map(|(state, label, icon, tone)| Count {
                label: text(label),
                icon,
                tone,
                count: number(self.channels.iter().filter(|c| c.status == state).count() as i64),
            })
            .collect()
    }
}

impl Measured {
    fn shown(self, guild_id: &str) -> Channel {
        let (_, label, _, tone) = STATES
            .into_iter()
            .find(|(state, ..)| *state == self.status)
            .unwrap_or(STATES[0]);
        Channel {
            sheet: channel_sheet(guild_id, &self.channel_id),
            id: self.channel_id,
            name: self.channel_name,
            state: text(label),
            tone,
            a_day: decimal(self.avg_msg_per_day, 1),
            users: decimal(self.unique_users_avg, 0),
            messages: number(self.total_messages),
            trend: match self.trend.as_str() {
                "UP" => "trending-up",
                "DOWN" => "trending-down",
                _ => "arrow-right",
            },
            confidence: self.confidence.map_or_else(|| "—".to_string(), percent_of),
            may_split: self.status == "OVERLOADED",
            may_archive: self.status == "DEAD",
        }
    }
}

impl Alert {
    fn shown(self, guild_id: &str, zone: &Tz) -> Raised {
        let kind = ALERTS.iter().find(|(kind, _)| *kind == self.kind);
        let outcome = OUTCOMES.iter().find(|(status, ..)| *status == self.status);
        let mut facts = Vec::new();
        if let Some(a_day) = self.avg_msg_per_day {
            let count = decimal(a_day, 1);
            facts.push(text_with(
                "channel_health_msg_per_day",
                &[("count", &count)],
            ));
        }
        if let Some(users) = self.unique_users_avg {
            let count = decimal(users, 0);
            facts.push(text_with("channel_health_users_avg", &[("count", &count)]));
        }
        facts.push(text_with(
            "channel_health_analysis_period",
            &[("days", &self.analysis_period.to_string())],
        ));
        Raised {
            id: self.id,
            sheet: channel_sheet(guild_id, &self.channel_id),
            channel: self.channel_name.unwrap_or(self.channel_id),
            kind: kind.map_or(self.kind, |(_, name)| text(name)),
            reason: self.reason,
            confidence: percent_of(self.confidence),
            facts,
            status: outcome.map_or(self.status, |(_, name, _)| text(name)),
            tone: outcome.map_or("neutral", |(.., tone)| tone),
            date: day(&self.created_at, zone),
        }
    }
}

impl Form {
    /// Without `saved`, what a server starts with.
    fn of(saved: Option<Settings>, channels: Vec<Choice>) -> Self {
        let is_new = saved.is_none();
        let settings = saved.unwrap_or(Settings {
            enabled: true,
            split_mode: MODES[0].0.to_owned(),
            archive_mode: MODES[0].0.to_owned(),
            weekly_digest_enabled: true,
            weekly_digest_day: 1,
            excluded_channel_ids: Vec::new(),
            limits: BALANCED.limits,
        });
        let modes = |picked: &str| {
            MODES
                .iter()
                .map(|(mode, name)| SelectOption::of(mode, name, *mode == picked))
                .collect()
        };
        let excluded: Vec<_> = settings
            .excluded_channel_ids
            .iter()
            .cloned()
            .map(Some)
            .collect();
        Self {
            is_new,
            enabled: settings.enabled,
            limits: settings.limits,
            split_modes: modes(&settings.split_mode),
            archive_modes: modes(&settings.archive_mode),
            channels: keeping(channels, &excluded.iter().collect::<Vec<_>>(), ""),
            excluded: settings.excluded_channel_ids,
            has_digest: settings.weekly_digest_enabled,
            days: DAYS
                .iter()
                .enumerate()
                .map(|(day, name)| {
                    SelectOption::of(&day.to_string(), name, day == settings.weekly_digest_day)
                })
                .collect(),
        }
    }
}

fn percent_of(confidence: f64) -> String {
    format!("{confidence:.0}%")
}
