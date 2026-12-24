//! Silent members: who writes, who only listens or reacts, who gives no sign,
//! and who just came. The thresholds and safeguards, the members by status
//! (`?status=`, `?q=`, `?page=` in the address), the cleanups done, and the
//! cleanup in two steps led by `components/analytics/ghosts.js`.
use std::collections::HashMap;

use runique::prelude::*;

use super::{
    dates::{instant, written_day},
    overview::Ask,
};
use crate::guild::access::Own;
use crate::guild::members::ghost_members;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice},
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{number, text, text_with},
};

const PAGE_SIZE: i64 = 25;

/// The statuses, in the order of the tiles: their names, their colour and
/// their icon.
static STATUSES: [Status; 4] = [
    Status {
        id: "ACTIVE",
        label: "ghost_status_active",
        description: "ghost_status_active_desc",
        color: "#10b981",
        icon: "message-circle",
    },
    Status {
        id: "SPECTATOR",
        label: "ghost_status_spectator",
        description: "ghost_status_spectator_desc",
        color: "#6366f1",
        icon: "eye",
    },
    Status {
        id: "INACTIVE",
        label: "ghost_status_inactive",
        description: "ghost_status_inactive_desc",
        color: "#f97316",
        icon: "ghost",
    },
    Status {
        id: "NEW",
        label: "ghost_status_new",
        description: "ghost_status_new_desc",
        color: "#a855f7",
        icon: "sparkles",
    },
];

/// The statuses a cleanup may aim at.
const PRUNABLE: [usize; 2] = [2, 1];

struct Status {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    color: &'static str,
    icon: &'static str,
}

/// What the address asks.
#[derive(Deserialize, Default)]
pub struct Asked {
    status: Option<String>,
    q: Option<String>,
    page: Option<String>,
}

/// What the bot answers to `/ghost-members`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct OverviewAnswer {
    distribution: Distribution,
    config: Option<Config>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Distribution {
    counts: HashMap<String, f64>,
    total: f64,
    last_computed_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Config {
    enabled: bool,
    inactive_days: i64,
    spectator_window_days: i64,
    grace_period_days: i64,
    protect_staff: bool,
    protect_boosters: bool,
    protected_role_ids: Vec<String>,
    max_prune_batch: i64,
    prune_reason: String,
}

/// What the bot answers to `/ghost-members/members`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct MembersAnswer {
    members: Vec<MemberAnswer>,
    total: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MemberAnswer {
    user_id: String,
    username: String,
    display_name: Option<String>,
    avatar_url: Option<String>,
    status: String,
    last_message_at: Option<String>,
    last_silent_activity_at: Option<String>,
    message_count: i64,
    voice_time_seconds: f64,
    protections: Vec<String>,
}

/// What the bot answers to `/ghost-members/runs`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RunsAnswer {
    runs: Vec<RunAnswer>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RunAnswer {
    executed_by_name: String,
    status: String,
    total_targeted: i64,
    success_count: i64,
    started_at: String,
}

/// What `components/analytics/ghosts.html` shows.
#[derive(Serialize)]
pub struct Ghosts {
    computed: String,
    may_manage: bool,
    /// Where the page previews a cleanup: `…/ghost-members`.
    api: String,
    /// Where it writes.
    here: String,
    tiles: Vec<Tile>,
    settings: Option<SettingsForm>,
    /// Sent with a cleanup, as the form holds it.
    prune_reason: String,
    members_count: String,
    filters: Vec<Filter>,
    search: SearchForm,
    rows: Vec<Row>,
    page_of: String,
    previous: Option<String>,
    next: Option<String>,
    runs: Vec<Run>,
    targets: Vec<Target>,
}

#[derive(Serialize)]
struct Tile {
    label: String,
    description: String,
    color: &'static str,
    icon: &'static str,
    count: String,
    /// In percent of all the members, rounded.
    share: i64,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct SettingsForm {
    enabled: bool,
    numbers: Vec<NumberField>,
    protect_staff: bool,
    protect_boosters: bool,
    roles: Vec<Choice>,
    protected_roles: Vec<String>,
}

#[derive(Serialize)]
struct NumberField {
    name: &'static str,
    label: String,
    help: String,
    min: i64,
    max: i64,
    value: i64,
}

#[derive(Serialize)]
struct Filter {
    label: String,
    href: String,
    active: bool,
    /// Its own colour when picked; empty for « all ».
    color: &'static str,
}

#[derive(Serialize)]
struct SearchForm {
    action: String,
    kept: Vec<super::filters::Field>,
    status: String,
    value: String,
}

#[derive(Serialize)]
struct Row {
    member: ShownMember,
    status: String,
    color: &'static str,
    last_message: String,
    last_silent: String,
    messages: String,
    voice: String,
    protections: Vec<String>,
}

#[derive(Serialize)]
struct Run {
    status: String,
    /// `success`, `warning` or `error`.
    tone: &'static str,
    entry: String,
    by: String,
}

#[derive(Serialize)]
struct Target {
    id: &'static str,
    label: String,
    color: &'static str,
    picked: bool,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, asked: &Asked, members: &MemberFiles<'_>) -> Option<Ghosts> {
    let settings = ask.settings;
    let status = asked
        .status
        .as_deref()
        .and_then(|asked| STATUSES.iter().find(|status| status.id == asked));
    let search = asked.q.as_deref().map(str::trim).unwrap_or_default();
    let page = asked
        .page
        .as_deref()
        .and_then(|page| page.parse::<i64>().ok())
        .unwrap_or(1)
        .max(1);
    let mut list_path = format!("/ghost-members/members?page={page}&pageSize={PAGE_SIZE}");
    if let Some(status) = status {
        list_path.push_str(&format!("&status={}", status.id));
    }
    if !search.is_empty() {
        list_path.push_str(&format!("&search={}", urlencoding::encode(search)));
    }
    let may_manage = ask.visit.member.access.can_manage_settings();
    let (overview, list, runs, roles) = tokio::join!(
        read_answer::<OverviewAnswer>(ghost_members::read(
            ask.visit.engine(),
            Own(ask.visit.member.clone())
        )),
        ask.visit.ask_bot::<MembersAnswer>(&list_path),
        read_answer::<RunsAnswer>(async {
            ghost_members::read_runs(
                ask.visit.engine(),
                Own(ask.visit.member.clone()),
                query_in("/ghost-members/runs")?,
            )
            .await
        }),
        async {
            if may_manage {
                form_choices::roles(ask.visit).await
            } else {
                None
            }
        },
    );
    let overview = overview?;
    let list = list.unwrap_or_default();
    let distribution = &overview.distribution;
    let zone = ask.zone;
    let date = |iso: &Option<String>| {
        iso.as_deref()
            .and_then(instant)
            .map_or_else(|| text("ghost_never"), |at| written_day(&at, zone))
    };
    let link = |status: Option<&str>, page: i64| {
        settings.href(
            "ghosts",
            &[
                ("status", status.map(str::to_string)),
                ("q", (!search.is_empty()).then(|| search.to_string())),
                ("page", (page > 1).then(|| page.to_string())),
            ],
        )
    };
    let picked = status.map(|status| status.id);
    let pages = ((list.total as f64 / PAGE_SIZE as f64).ceil() as i64).max(1);
    let config = overview.config.as_ref();
    Some(Ghosts {
        computed: match &distribution.last_computed_at {
            Some(_) => text_with(
                "ghost_last_computed",
                &[("date", &date(&distribution.last_computed_at))],
            ),
            None => text("ghost_never_computed"),
        },
        may_manage,
        api: format!("{}/ghost-members", ask.api),
        here: format!("{}/ghosts", ask.here),
        tiles: STATUSES
            .iter()
            .map(|status| {
                let count = distribution.counts.get(status.id).copied().unwrap_or(0.0);
                Tile {
                    label: text(status.label),
                    description: text(status.description),
                    color: status.color,
                    icon: status.icon,
                    count: number(count as i64),
                    share: if distribution.total > 0.0 {
                        (count / distribution.total * 100.0).round() as i64
                    } else {
                        0
                    },
                    // Picked again, a status frees the list.
                    href: link((picked != Some(status.id)).then_some(status.id), 1),
                    active: picked == Some(status.id),
                }
            })
            .collect(),
        settings: config.filter(|_| may_manage).map(|config| SettingsForm {
            enabled: config.enabled,
            numbers: vec![
                NumberField {
                    name: "inactiveDays",
                    label: text("ghost_inactive_days"),
                    help: text("ghost_inactive_days_help"),
                    min: 7,
                    max: 730,
                    value: config.inactive_days,
                },
                NumberField {
                    name: "spectatorWindowDays",
                    label: text("ghost_spectator_window"),
                    help: text("ghost_spectator_window_help"),
                    min: 1,
                    max: 365,
                    value: config.spectator_window_days,
                },
                NumberField {
                    name: "gracePeriodDays",
                    label: text("ghost_grace_period"),
                    help: text("ghost_grace_period_help"),
                    min: 0,
                    max: 365,
                    value: config.grace_period_days,
                },
                NumberField {
                    name: "maxPruneBatch",
                    label: text("ghost_max_batch"),
                    help: text("ghost_max_batch_help"),
                    min: 1,
                    max: 500,
                    value: config.max_prune_batch,
                },
            ],
            protect_staff: config.protect_staff,
            protect_boosters: config.protect_boosters,
            roles: roles
                .clone()
                .unwrap_or_default()
                .into_iter()
                .map(|role| Choice {
                    name: format!("@{}", role.name),
                    ..role
                })
                .collect(),
            protected_roles: config.protected_role_ids.clone(),
        }),
        prune_reason: config
            .map(|config| config.prune_reason.clone())
            .unwrap_or_default(),
        members_count: list.total.to_string(),
        filters: std::iter::once(Filter {
            label: text("ghost_filter_all"),
            href: link(None, 1),
            active: picked.is_none(),
            color: "",
        })
        .chain(STATUSES.iter().map(|status| Filter {
            label: text(status.label),
            href: link(Some(status.id), 1),
            active: picked == Some(status.id),
            color: status.color,
        }))
        .collect(),
        search: SearchForm {
            action: settings.address("ghosts"),
            kept: settings.kept_fields(&["status", "q", "page"]),
            status: picked.unwrap_or_default().to_string(),
            value: search.to_string(),
        },
        rows: list
            .members
            .iter()
            .map(|member| {
                let status = STATUSES.iter().find(|status| status.id == member.status);
                Row {
                    member: members.show(
                        &member.user_id,
                        Some(
                            member
                                .display_name
                                .as_deref()
                                .filter(|name| !name.is_empty())
                                .unwrap_or(&member.username),
                        ),
                        member.avatar_url.as_deref(),
                    ),
                    status: status
                        .map_or_else(|| member.status.clone(), |status| text(status.label)),
                    color: status.map_or("#747f8d", |status| status.color),
                    last_message: date(&member.last_message_at),
                    last_silent: date(&member.last_silent_activity_at),
                    messages: number(member.message_count),
                    voice: written_voice(member.voice_time_seconds),
                    protections: member
                        .protections
                        .iter()
                        .map(|protection| protection_label(protection))
                        .collect(),
                }
            })
            .collect(),
        page_of: text_with(
            "ghost_page_of",
            &[("page", &page.to_string()), ("pages", &pages.to_string())],
        ),
        previous: (page > 1).then(|| link(picked, page - 1)),
        next: (page < pages).then(|| link(picked, page + 1)),
        runs: runs
            .unwrap_or_default()
            .runs
            .iter()
            .map(|run| Run {
                tone: match run.status.as_str() {
                    "COMPLETED" => "success",
                    "PARTIAL" => "warning",
                    _ => "error",
                },
                status: run.status.clone(),
                entry: text_with(
                    "ghost_history_entry",
                    &[
                        ("n", &run.success_count.to_string()),
                        ("t", &run.total_targeted.to_string()),
                    ],
                ),
                by: format!(
                    "{} · {}",
                    run.executed_by_name,
                    date(&Some(run.started_at.clone()))
                ),
            })
            .collect(),
        targets: PRUNABLE
            .iter()
            .map(|at| {
                let status = &STATUSES[*at];
                Target {
                    id: status.id,
                    label: text(status.label),
                    color: status.color,
                    picked: status.id == "INACTIVE",
                }
            })
            .collect(),
    })
}

/// `-` under a minute, then `12 min`, then `3 h`.
fn written_voice(seconds: f64) -> String {
    if seconds < 60.0 {
        return "-".to_string();
    }
    let hours = (seconds / 3600.0).floor();
    if hours > 0.0 {
        format!("{hours} h")
    } else {
        format!("{} min", (seconds / 60.0).floor())
    }
}

fn protection_label(protection: &str) -> String {
    match protection {
        "STAFF" => text("ghost_protection_staff"),
        "BOOSTER" => text("ghost_protection_booster"),
        "PROTECTED_ROLE" => text("ghost_protection_protected_role"),
        "GRACE_PERIOD" => text("ghost_protection_grace_period"),
        "BOT" => text("ghost_protection_bot"),
        other => other.to_string(),
    }
}
