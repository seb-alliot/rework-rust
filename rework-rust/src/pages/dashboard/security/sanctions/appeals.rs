//! The tab « Appels » : what the sanctioned contest, as `BanAppeals.svelte`.
//! The requests waiting, those decided, the settings of the public form and
//! who may no longer contest; `?view=` picks among them, `?appeal=` opens one.
use std::collections::HashMap;

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::serde_json::{self, Value};
use runique::prelude::*;

use super::history::Asked;
use crate::guild::custom_forms;
use crate::guild::moderation::ban_appeals;
use crate::guild::staff_server;
use crate::pages::dashboard::shared::route_answers::{path_with, query_in, read_answer};
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice},
    member_visit::Visit,
    shown_members::MemberFiles,
    translated_texts::{date_and_time, text, text_with},
};

/// The sub-tabs: the first is at the tab's address.
const VIEWS: [&str; 4] = ["queue", "history", "config", "blacklist"];

/// The types that may be contested, in the bot's order.
const SANCTION_TYPES: [&str; 6] = ["WARN", "TIMEOUT", "KICK", "SOFTBAN", "TEMP_BAN", "BAN"];

#[derive(Deserialize)]
struct List {
    #[serde(default)]
    appeals: Vec<Appeal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Appeal {
    id: String,
    user_id: String,
    user_tag: Option<String>,
    avatar: Option<String>,
    #[serde(default)]
    data: serde_json::Map<String, Value>,
    status: String,
    ban_reason: Option<String>,
    info_request: Option<String>,
    info_response: Option<String>,
    decided_by_tag: Option<String>,
    decision_reason: Option<String>,
    decided_at: Option<DateTime<Utc>>,
    #[serde(default)]
    dm_delivered: bool,
    created_at: DateTime<Utc>,
    #[serde(default)]
    messages: Option<Vec<Message>>,
    #[serde(default)]
    sanctions: Option<Vec<Item>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    author: String,
    author_tag: Option<String>,
    content: String,
    created_at: DateTime<Utc>,
}

/// A sanction contested by the request.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    sanction_id: Option<String>,
    sanction_type: String,
    #[serde(default)]
    sanction_reason: String,
    sanction_created_at: DateTime<Utc>,
    moderator_tag: Option<String>,
    member_statement: Option<String>,
    outcome: String,
    outcome_note: Option<String>,
}

/// `/appeals/{id}`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    appeal: Appeal,
    #[serde(default)]
    sanctions: Vec<PastSanction>,
    #[serde(default)]
    previous_appeals: Vec<PreviousAppeal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PastSanction {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    reason: String,
    created_at: DateTime<Utc>,
    moderator_tag: Option<String>,
    archived_at: Option<String>,
    #[serde(default = "yes")]
    appealable: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreviousAppeal {
    status: String,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct ConfigAnswer {
    config: Option<Config>,
}

/// `/appeals/config`, with the defaults of `BanAppeals.svelte`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    #[serde(default)]
    enabled: bool,
    form_id: Option<String>,
    staff_channel_id: Option<String>,
    invite_channel_id: Option<String>,
    #[serde(default = "thirty")]
    cooldown_days: i64,
    welcome_text: Option<String>,
    accept_message: Option<String>,
    deny_message: Option<String>,
    #[serde(default)]
    notify_on_ban_dm: bool,
    #[serde(default)]
    appeal_verification: bool,
    #[serde(default = "yes")]
    appeal_save_ip: bool,
    #[serde(default = "yes")]
    appeal_save_device: bool,
    appeal_verification_level: Option<String>,
    #[serde(default)]
    appealable_types: Vec<String>,
    max_sanctions_per_appeal: Option<i64>,
    appeal_window_days: Option<i64>,
    cooldown_by_type: Option<HashMap<String, i64>>,
    form_id_by_type: Option<HashMap<String, String>>,
    #[serde(default)]
    notify_on_sanction_dm: bool,
    #[serde(default = "yes")]
    exclude_issuing_moderator: bool,
    #[serde(default = "yes")]
    notify_issuing_moderator: bool,
}

fn thirty() -> i64 {
    30
}

#[derive(Deserialize)]
struct Forms {
    #[serde(default)]
    forms: Vec<Choice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StaffServer {
    #[serde(default)]
    channels: Vec<Choice>,
    staff_guild_name: Option<String>,
}

#[derive(Deserialize)]
struct Blacklist {
    #[serde(default)]
    entries: Vec<Barred>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Barred {
    user_id: String,
    reason: Option<String>,
    added_by_tag: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Stats {
    #[serde(default)]
    stats: Vec<ModeratorStat>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModeratorStat {
    moderator_user_id: String,
    moderator_tag: Option<String>,
    contested: i64,
    overturned: i64,
    overturn_rate: f64,
}

#[derive(Serialize)]
pub struct Appeals {
    views: Vec<View>,
    view: &'static str,
    list: Vec<ShownAppeal>,
    empty: String,
    config: Option<ShownConfig>,
    blacklist: Vec<ShownBarred>,
    /// The public form, written by the script with the page's origin.
    public_path: String,
}

#[derive(Serialize)]
struct View {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct ShownAppeal {
    id: String,
    name: String,
    initial: String,
    avatar: Option<String>,
    meta: String,
    status: String,
    status_tone: &'static str,
    /// Opens it, or closes it when it is open.
    href: String,
    detail: Option<ShownDetail>,
}

#[derive(Serialize)]
struct ShownDetail {
    member_file: Option<String>,
    is_open: bool,
    items_title: String,
    items: Vec<ShownItem>,
    answers: Vec<Answer>,
    messages: Vec<ShownMessage>,
    waits_member: bool,
    history_title: String,
    history: Vec<ShownPast>,
    previous_title: String,
    previous: Vec<ShownPrevious>,
    decision_hint: String,
    decision: Option<Decision>,
}

#[derive(Serialize)]
struct ShownItem {
    id: String,
    title: String,
    meta: String,
    reason: String,
    is_gone: bool,
    outcome: String,
    outcome_tone: &'static str,
    statement: Option<String>,
    /// The verdict picked first: the one given, else « upheld ».
    picked: String,
    may_decide: bool,
    note: Option<String>,
}

#[derive(Serialize)]
struct Answer {
    label: String,
    value: String,
}

#[derive(Serialize)]
struct ShownMessage {
    is_staff: bool,
    author: String,
    date: String,
    content: String,
}

#[derive(Serialize)]
struct ShownPast {
    kind: String,
    meta: String,
    reason: String,
    archived: bool,
    locked: bool,
}

#[derive(Serialize)]
struct ShownPrevious {
    date: String,
    status: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Decision {
    label: String,
    by: Option<String>,
    at: Option<String>,
    reason: Option<String>,
    delivered: bool,
}

#[derive(Serialize)]
struct ShownConfig {
    enabled: bool,
    enable_desc: String,
    dm_on_ban_desc: String,
    form_id: String,
    forms: Vec<Choice>,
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
    stats: Vec<ShownStat>,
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

#[derive(Serialize)]
struct ShownStat {
    name: String,
    row: String,
}

#[derive(Serialize)]
struct ShownBarred {
    user_id: String,
    title: String,
    meta: String,
}

impl Appeals {
    pub async fn ask(
        visit: &Visit,
        members: &MemberFiles<'_>,
        asked: &Asked,
        here: &str,
        zone: &Tz,
    ) -> Option<Self> {
        let view = VIEWS
            .iter()
            .copied()
            .find(|view| Some(*view) == asked.one("view"))
            .unwrap_or("queue");
        let opened = asked.one("appeal").map(str::to_string);
        let (list, config, blacklist, detail) = tokio::join!(
            read_answer::<List>(async {
                ban_appeals::read(visit.engine(), visit.member.clone(), query_in("/appeals")?).await
            }),
            read_answer::<ConfigAnswer>(ban_appeals::read_settings(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<Blacklist>(ban_appeals::read_blacklist(
                visit.engine(),
                visit.member.clone()
            )),
            async {
                let id = opened.as_deref()?;
                read_answer::<Detail>(async {
                    ban_appeals::read_one(
                        visit.engine(),
                        visit.member.clone(),
                        path_with("appeal_id", id)?,
                    )
                    .await
                })
                .await
            },
        );
        let appeals = list?.appeals;
        let blacklist = blacklist
            .map(|blacklist| blacklist.entries)
            .unwrap_or_default();
        let config = config.and_then(|answer| answer.config);
        let cooldown = config.as_ref().map_or(30, |config| config.cooldown_days);
        let is_waiting = |status: &str| matches!(status, "PENDING" | "NEEDS_INFO");
        let queue_count = appeals
            .iter()
            .filter(|appeal| is_waiting(&appeal.status))
            .count();
        let view_address = |view: &str| {
            if view == "queue" {
                here.to_string()
            } else {
                format!("{here}?view={view}")
            }
        };
        let views = VIEWS
            .iter()
            .map(|each| View {
                label: match *each {
                    "queue" => text_with("ba_tab_queue", &[("count", &queue_count.to_string())]),
                    "history" => text("ba_tab_history"),
                    "config" => text("ba_tab_config"),
                    _ => text_with(
                        "ba_tab_blacklist",
                        &[("count", &blacklist.len().to_string())],
                    ),
                },
                href: view_address(each),
                active: *each == view,
            })
            .collect();
        let mut detail = detail;
        let list = match view {
            "queue" | "history" => appeals
                .into_iter()
                .filter(|appeal| is_waiting(&appeal.status) == (view == "queue"))
                .map(|appeal| {
                    let is_opened = opened.as_deref() == Some(&appeal.id);
                    let base = view_address(view);
                    let separator = if base.contains('?') { '&' } else { '?' };
                    let shown = is_opened
                        .then(|| detail.take())
                        .flatten()
                        .map(|detail| show_detail(detail, &appeal, members, cooldown, zone));
                    show_appeal(
                        appeal,
                        if is_opened {
                            base.clone()
                        } else {
                            format!("{base}{separator}appeal=")
                        },
                        is_opened,
                        shown,
                        zone,
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        let shown_config = if view == "config" {
            let (forms, channels, staff, stats) = tokio::join!(
                read_answer::<Forms>(async {
                    custom_forms::read(
                        visit.engine(),
                        visit.member.clone(),
                        query_in("/custom-forms")?,
                    )
                    .await
                }),
                form_choices::text_channels(visit),
                read_answer::<StaffServer>(staff_server::channels::read(
                    visit.engine(),
                    visit.member.clone()
                )),
                read_answer::<Stats>(ban_appeals::read_moderators(
                    visit.engine(),
                    visit.member.clone()
                )),
            );
            config.map(|config| {
                show_config(
                    config,
                    forms.map(|forms| forms.forms).unwrap_or_default(),
                    channels.unwrap_or_default(),
                    staff,
                    stats.map(|stats| stats.stats).unwrap_or_default(),
                )
            })
        } else {
            None
        };
        Some(Self {
            views,
            view,
            empty: text(if view == "queue" {
                "ba_empty_queue"
            } else {
                "ba_empty_history"
            }),
            list,
            config: shown_config,
            blacklist: blacklist
                .into_iter()
                .map(|entry| {
                    let date = date_and_time(&entry.created_at, zone);
                    let added = match &entry.added_by_tag {
                        Some(tag) => {
                            text_with("ba_blacklist_added_by", &[("tag", tag), ("date", &date)])
                        }
                        None => text_with("ba_blacklist_added", &[("date", &date)]),
                    };
                    ShownBarred {
                        title: text_with("ba_blacklist_id", &[("id", &entry.user_id)]),
                        meta: format!(
                            "{} {added}",
                            entry
                                .reason
                                .clone()
                                .filter(|reason| !reason.is_empty())
                                .unwrap_or_else(|| text("ba_no_reason"))
                        ),
                        user_id: entry.user_id,
                    }
                })
                .collect(),
            public_path: format!("/appeal/{}", visit.guild_id()),
        })
    }
}

fn type_label(kind: &str) -> String {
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
fn status_of(status: &str) -> (String, &'static str) {
    match status {
        "NEEDS_INFO" => (text("ba_status_needs_info"), "info"),
        "ACCEPTED" => (text("ba_status_accepted"), "success"),
        "DENIED" => (text("ba_status_denied"), "error"),
        "DENIED_PERMANENT" => (text("ba_status_denied_permanent"), "dark"),
        _ => (text("ba_status_pending"), "warning"),
    }
}

fn outcome_of(outcome: &str) -> (String, &'static str) {
    match outcome {
        "UPHELD" => (text("ba_outcome_upheld"), "neutral"),
        "ARCHIVED" => (text("ba_outcome_archived"), "success"),
        "DELETED" => (text("ba_outcome_deleted"), "error"),
        "LOCKED" => (text("ba_outcome_locked"), "dark"),
        _ => (text("ba_outcome_pending"), "warning"),
    }
}

fn show_appeal(
    appeal: Appeal,
    href: String,
    is_opened: bool,
    detail: Option<ShownDetail>,
    zone: &Tz,
) -> ShownAppeal {
    let name = appeal
        .user_tag
        .clone()
        .filter(|tag| !tag.is_empty())
        .unwrap_or_else(|| appeal.user_id.clone());
    let mut meta = date_and_time(&appeal.created_at, zone);
    if let Some(items) = appeal.sanctions.as_ref().filter(|items| !items.is_empty()) {
        meta.push_str(&format!(
            " · {}",
            text_with("ba_contested_count", &[("count", &items.len().to_string())])
        ));
    }
    if let Some(reason) = &appeal.ban_reason {
        meta.push_str(&format!(" · {} {reason}", text("ba_ban_label")));
    }
    let (status, status_tone) = status_of(&appeal.status);
    ShownAppeal {
        href: if is_opened {
            href
        } else {
            format!("{href}{}", urlencoding::encode(&appeal.id))
        },
        initial: appeal
            .user_tag
            .as_deref()
            .unwrap_or("?")
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string(),
        avatar: appeal.avatar.as_ref().map(|avatar| {
            format!(
                "https://cdn.discordapp.com/avatars/{}/{avatar}.png?size=64",
                appeal.user_id
            )
        }),
        id: appeal.id,
        name,
        meta,
        status,
        status_tone,
        detail,
    }
}

fn show_detail(
    detail: Detail,
    listed: &Appeal,
    members: &MemberFiles<'_>,
    cooldown: i64,
    zone: &Tz,
) -> ShownDetail {
    let appeal = detail.appeal;
    let is_open = matches!(appeal.status.as_str(), "PENDING" | "NEEDS_INFO");
    let items = appeal.sanctions.unwrap_or_default();
    let messages = appeal.messages.unwrap_or_default();
    let mut shown_messages: Vec<ShownMessage> = messages
        .iter()
        .map(|message| ShownMessage {
            is_staff: message.author == "staff",
            author: if message.author == "staff" {
                text_with(
                    "ba_staff_named",
                    &[(
                        "tag",
                        message.author_tag.as_deref().unwrap_or(&text("ba_unknown")),
                    )],
                )
            } else {
                text("ba_member")
            },
            date: date_and_time(&message.created_at, zone),
            content: message.content.clone(),
        })
        .collect();
    // The oldest requests have no messages: their question and its answer.
    if shown_messages.is_empty()
        && let Some(question) = &appeal.info_request
    {
        shown_messages.push(ShownMessage {
            is_staff: true,
            author: text("ba_staff"),
            date: String::new(),
            content: question.clone(),
        });
        if let Some(answer) = &appeal.info_response {
            shown_messages.push(ShownMessage {
                is_staff: false,
                author: text("ba_member"),
                date: String::new(),
                content: answer.clone(),
            });
        }
    }
    let waits_member = appeal.status == "NEEDS_INFO"
        && messages
            .last()
            .is_none_or(|message| message.author == "staff");
    ShownDetail {
        member_file: members
            .show(&listed.user_id, listed.user_tag.as_deref(), None)
            .file,
        is_open,
        items_title: text_with(
            "ba_contested_sanctions",
            &[("count", &items.len().to_string())],
        ),
        items: items
            .into_iter()
            .map(|item| {
                let (outcome, outcome_tone) = outcome_of(&item.outcome);
                let mut meta = format!(" · {}", date_and_time(&item.sanction_created_at, zone));
                if let Some(tag) = &item.moderator_tag {
                    meta.push_str(&format!(" · {tag}"));
                }
                ShownItem {
                    title: type_label(&item.sanction_type),
                    meta,
                    reason: item.sanction_reason,
                    is_gone: item.sanction_id.is_none(),
                    outcome,
                    outcome_tone,
                    statement: item
                        .member_statement
                        .filter(|statement| !statement.is_empty()),
                    picked: if item.outcome == "PENDING" {
                        "UPHELD".to_string()
                    } else {
                        item.outcome.clone()
                    },
                    may_decide: is_open && item.sanction_id.is_some(),
                    note: item.outcome_note.filter(|note| !note.is_empty()),
                    id: item.id,
                }
            })
            .collect(),
        answers: appeal
            .data
            .iter()
            .map(|(key, value)| {
                let label = key.strip_prefix("appeal_").unwrap_or(key).replace('_', " ");
                let value = match value {
                    Value::Array(values) => {
                        values.iter().map(written).collect::<Vec<_>>().join(", ")
                    }
                    other => written(other),
                };
                Answer { label, value }
            })
            .collect(),
        messages: shown_messages,
        waits_member,
        history_title: text_with(
            "ba_sanction_history",
            &[("count", &detail.sanctions.len().to_string())],
        ),
        history: detail
            .sanctions
            .into_iter()
            .map(|sanction| {
                let mut meta = format!(" · {}", date_and_time(&sanction.created_at, zone));
                if let Some(tag) = &sanction.moderator_tag {
                    meta.push_str(&format!(" · {tag}"));
                }
                ShownPast {
                    kind: type_label(&sanction.kind),
                    meta,
                    reason: sanction.reason,
                    archived: sanction.archived_at.is_some(),
                    locked: !sanction.appealable,
                }
            })
            .collect(),
        previous_title: text_with(
            "ba_previous_appeals",
            &[("count", &detail.previous_appeals.len().to_string())],
        ),
        previous: detail
            .previous_appeals
            .into_iter()
            .map(|previous| {
                let (status, tone) = status_of(&previous.status);
                ShownPrevious {
                    date: date_and_time(&previous.created_at, zone),
                    status,
                    tone,
                }
            })
            .collect(),
        decision_hint: text_with("ba_decision_hint", &[("days", &cooldown.to_string())]),
        decision: (!is_open).then(|| Decision {
            label: text_with(
                "ba_decision_label",
                &[("status", &status_of(&appeal.status).0)],
            ),
            by: appeal
                .decided_by_tag
                .as_ref()
                .map(|tag| text_with("ba_decided_by", &[("tag", tag)])),
            at: appeal
                .decided_at
                .as_ref()
                .map(|at| text_with("ba_decided_at", &[("date", &date_and_time(at, zone))])),
            reason: appeal
                .decision_reason
                .clone()
                .filter(|reason| !reason.is_empty()),
            delivered: appeal.dm_delivered,
        }),
    }
}

/// A value of an answer, as `String(value)` writes it.
fn written(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}

fn show_config(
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

/// As JavaScript writes a number: no `.0` for a whole one.
fn format_rate(rate: f64) -> String {
    if rate.fract() == 0.0 {
        format!("{}", rate as i64)
    } else {
        rate.to_string()
    }
}
