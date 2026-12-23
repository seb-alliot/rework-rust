//! `/dashboard/{guild_id}/security/filters/tags`: the automod of the servers'
//! tags (`/tag-automod`), as `TagAutomod.svelte`. Each part saves as it changes.
//! `?templates=1` shows the templates; `?rule=new` or `?rule={id}` opens the
//! assistant (`wizard.rs`), `&template=` filling it and `&server=` aiming it;
//! `?events=` shows more of the journal.
pub mod labels;
mod texts;
mod wizard;

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use self::{
    labels::{
        Action, action_label, action_text, actions, minutes_written, status_of, trigger_label,
    },
    wizard::{Target, Wizard},
};
use super::{
    filter_tabs::{FILTERS, filter_page, filter_tabs},
    settings_cards::{Config, is_on, listed},
};
use crate::common::{format::is_discord_id, response::Failure};
use crate::guild::access::Own;
use crate::guild::automod::tag_automod;
use crate::guild::automod::tag_automod::events;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, keeping},
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, day_and_time, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/tag_automod.html";
const TAB: &str = "tags";
const MODULE: &str = "raid_protection";
/// The journal, by pages of this many; the bot gives 100 at most.
const EVENTS_PAGE: u32 = 20;
const MOST_EVENTS: u32 = 100;

/// The lists kept by Kotbo, as `@kotbo/shared` names them.
const PRESET_CATEGORIES: [(&str, &str, &str); 4] = [
    (
        "HATE",
        "tam_preset_cat_hate",
        "1488 · 14 · 88 · HH · SS · KKK · AKIA · WPWW",
    ),
    (
        "ANTISEMITISM",
        "tam_preset_cat_antisemitism",
        "ZOG · JQ · 6MWE",
    ),
    (
        "EXTREMISM",
        "tam_preset_cat_extremism",
        "ISIS · ISIL · AWD · NSM · NRM",
    ),
    (
        "POLITICS",
        "tam_preset_cat_politics",
        "RN · LFI · PS · LR · EELV · PCF · REC · NPA · MAGA · GOP",
    ),
];

#[derive(Deserialize, Default)]
pub struct Asked {
    #[serde(default)]
    templates: Option<String>,
    #[serde(default)]
    rule: Option<String>,
    #[serde(default)]
    template: Option<String>,
    /// The server a new rule aims at, as its sheet asks.
    #[serde(default)]
    server: Option<String>,
    #[serde(default)]
    events: Option<u32>,
}

/// `/tag-automod/search`.
#[derive(Default, Deserialize)]
struct FoundServers {
    servers: Vec<Target>,
}

/// `/tag-automod`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    #[serde(default)]
    config: Config,
    #[serde(default)]
    configured: bool,
    #[serde(default)]
    rules: Vec<Rule>,
    #[serde(default)]
    max_rules: usize,
    own_tag: Option<String>,
    own_badge_url: Option<String>,
    #[serde(default)]
    jail_configured: bool,
    #[serde(default)]
    fleet_min_reporters: u32,
    #[serde(default)]
    stats: Stats,
    #[serde(default)]
    waves: Vec<Wave>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Stats {
    #[serde(default)]
    members_with_other_tag: u64,
    #[serde(default)]
    events7d: u64,
    #[serde(default)]
    by_status: HashMap<String, u64>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub enabled: bool,
    pub effect: String,
    pub target_type: String,
    pub target_guild_id: Option<String>,
    pub target_name: Option<String>,
    pub target_icon: Option<String>,
    pub pattern: Option<String>,
    pub match_mode: String,
    pub action: String,
    pub duration_min: Option<i64>,
    pub role_id: Option<String>,
    pub message: Option<String>,
    pub escalate_after_min: Option<i64>,
    pub escalate_action: Option<String>,
    pub escalate_duration_min: Option<i64>,
    pub expires_at: Option<DateTime<Utc>>,
    pub source: String,
    #[serde(default)]
    pub fleet_blocks: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wave {
    id: String,
    tag: Option<String>,
    #[serde(default)]
    user_ids: Vec<String>,
    kind: String,
    status: String,
    created_at: DateTime<Utc>,
}

/// `/tag-automod/events`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Events {
    #[serde(default)]
    events: Vec<Event>,
    #[serde(default)]
    has_more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    user_id: String,
    user_tag: Option<String>,
    tag: Option<String>,
    trigger: String,
    action: String,
    status: String,
    due_at: Option<DateTime<Utc>>,
    escalate_action: Option<String>,
    created_at: DateTime<Utc>,
}

/// What `pages/dashboard/security/tag_automod.html` shows.
#[derive(Serialize)]
struct TagsPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    may_manage: bool,
    /// The settings as the bot has them, read by the template.
    config: Value,
    state: Shown,
    own_tag: Option<String>,
    own_badge_url: Option<String>,
    other_tags: u64,
    events7d: u64,
    events_hint: String,
    no_jail: bool,
    is_new: bool,
    /// The templates, shown on a new server or when asked.
    templates: Option<Templates>,
    rules_desc: String,
    may_add: bool,
    new_rule: String,
    rules: Vec<ShownRule>,
    wave_blocks: Vec<WaveBlock>,
    /// The actions offered to the detections: neither a role nor a ticket.
    actions: Vec<Action>,
    wave_presets: Vec<WavePreset>,
    block_hours: Vec<Pick>,
    preset_on: bool,
    presets: Vec<Preset>,
    preset_excluded: String,
    shared_hint: String,
    has_allow_rule: bool,
    add_allowed: String,
    channels: Vec<Pick>,
    roles: Vec<Choice>,
    exempt_roles: Vec<String>,
    events: Vec<ShownEvent>,
    more_events: String,
    waves: Vec<ShownWave>,
    wizard: Option<Wizard>,
    scan_texts: String,
}

/// A text and what it says beneath.
#[derive(Serialize)]
struct Shown {
    title: String,
    description: String,
}

#[derive(Serialize)]
struct Templates {
    title: String,
    description: String,
    list: Vec<Template>,
}

/// One opens the assistant filled (`href`); the others save at once (`body`).
#[derive(Serialize)]
struct Template {
    icon: &'static str,
    title: String,
    description: String,
    href: String,
    body: String,
}

#[derive(Serialize)]
struct ShownRule {
    id: String,
    name: String,
    icon_url: Option<String>,
    icon: &'static str,
    target: String,
    enabled: bool,
    allowed: bool,
    action: String,
    escalation: String,
    fleet: String,
    edit: String,
    deleted: String,
    delete_label: String,
}

#[derive(Serialize)]
struct WaveBlock {
    id: String,
    text: String,
    delete_label: String,
}

#[derive(Serialize)]
struct WavePreset {
    label: String,
    detail: &'static str,
    body: String,
    active: bool,
}

#[derive(Serialize)]
struct Pick {
    value: String,
    label: String,
    picked: bool,
}

#[derive(Serialize)]
struct Preset {
    value: &'static str,
    label: String,
    tags: &'static str,
    ticked: bool,
}

#[derive(Serialize)]
struct ShownEvent {
    id: String,
    user: String,
    profile: String,
    tag: String,
    trigger: String,
    action: String,
    status: String,
    tone: &'static str,
    pending: String,
    when: String,
}

#[derive(Serialize)]
struct ShownWave {
    id: String,
    kind: String,
    tag: String,
    status: String,
    when: String,
}

pub async fn tag_automod(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Result<Response, Failure> {
    let shown_events = asked
        .events
        .unwrap_or(EVENTS_PAGE)
        .clamp(EVENTS_PAGE, MOST_EVENTS);
    let events_path = format!("/tag-automod/events?limit={shown_events}");
    let (shell, answer, events, channels, roles, zone, target) = tokio::join!(
        page_frame::load(&engine, &visit.member, FILTERS),
        read_answer::<Answer>(tag_automod::overview::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        read_answer::<Events>(async {
            events::read(
                visit.engine(),
                Own(visit.member.clone()),
                query_in(&events_path)?,
            )
            .await
        }),
        form_choices::text_channels(&visit),
        form_choices::roles(&visit),
        visit.timezone(&engine),
        aimed_at(&visit, asked.server.as_deref()),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let here = filter_page(id, TAB);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let content = answer.map(|answer| {
        let config = answer.config;
        let (rules, wave_rules): (Vec<Rule>, Vec<Rule>) = answer
            .rules
            .into_iter()
            .partition(|rule| rule.source != "WAVE");
        let is_new = !answer.configured && rules.is_empty() && wave_rules.is_empty();
        let text_of = |name: &str| {
            config
                .get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let number_of = |name: &str| config.get(name).and_then(Value::as_i64);
        let enabled = is_on(&config, "enabled");
        let testing = is_on(&config, "testMode");
        let state = match (enabled, testing) {
            (false, _) => ("tam_state_off", "tam_state_off_desc"),
            (true, true) => ("tam_state_test", "tam_state_test_desc"),
            (true, false) => ("tam_state_on", "tam_state_on_desc"),
        };
        let wizard_rule = asked.rule.as_deref().and_then(|asked| match asked {
            "new" => Some(None),
            id => rules
                .iter()
                .find(|rule| rule.id == id)
                .map(|rule| Some(rule.clone())),
        });
        let templates = (is_new || asked.templates.is_some()).then(|| Templates {
            title: text(if is_new {
                "tam_start_title"
            } else {
                "tam_templates_title"
            }),
            description: text(if is_new {
                "tam_start_desc"
            } else {
                "tam_templates_desc"
            }),
            list: templates(&here),
        });
        let mode = text_of("waveMode");
        let threshold = number_of("waveThreshold");
        let window = number_of("waveWindowSec");
        let ticked = listed(&config, "presetCategories");
        let alert = config
            .get("alertChannelId")
            .and_then(Value::as_str)
            .map(str::to_string);
        let channels = keeping(channels.unwrap_or_default(), &[&alert], "");
        let mut channel_picks = vec![Pick {
            value: String::new(),
            label: text("tam_alert_channel_ph"),
            picked: alert.is_none(),
        }];
        channel_picks.extend(channels.iter().map(|channel| Pick {
            picked: Some(&channel.id) == alert.as_ref(),
            value: channel.id.clone(),
            label: channel.name.clone(),
        }));
        let roles: Vec<Choice> = roles
            .unwrap_or_default()
            .into_iter()
            .filter(|role| role.name != "@@everyone" && role.name != "@everyone")
            .map(|role| Choice {
                name: role.name.trim_start_matches('@').to_string(),
                id: role.id,
            })
            .collect();
        let events = events.unwrap_or_default();
        let wizard = wizard_rule.map(|editing| {
            Wizard::of(
                editing,
                asked.template.as_deref(),
                target,
                answer.jail_configured,
                &roles,
                &here,
                id,
            )
        });
        Content {
            may_manage,
            state: Shown {
                title: text(state.0),
                description: text(state.1),
            },
            own_tag: answer.own_tag,
            own_badge_url: answer.own_badge_url,
            other_tags: answer.stats.members_with_other_tag,
            events7d: answer.stats.events7d,
            events_hint: text_with(
                "tam_stat_events_hint",
                &[
                    (
                        "applied",
                        &answer
                            .stats
                            .by_status
                            .get("APPLIED")
                            .copied()
                            .unwrap_or(0)
                            .to_string(),
                    ),
                    (
                        "test",
                        &answer
                            .stats
                            .by_status
                            .get("DRY_RUN")
                            .copied()
                            .unwrap_or(0)
                            .to_string(),
                    ),
                ],
            ),
            no_jail: !answer.jail_configured && rules.iter().any(|rule| rule.action == "JAIL"),
            is_new,
            templates,
            rules_desc: text_with(
                "tam_rules_desc",
                &[
                    ("count", &rules.len().to_string()),
                    ("max", &answer.max_rules.to_string()),
                ],
            ),
            may_add: rules.len() < answer.max_rules,
            new_rule: format!("{here}?rule=new"),
            has_allow_rule: rules.iter().any(|rule| rule.effect == "ALLOW"),
            add_allowed: format!("{here}?rule=new&template=friends"),
            wave_blocks: wave_rules
                .iter()
                .map(|rule| WaveBlock {
                    id: rule.id.clone(),
                    text: format!(
                        "{} · {}",
                        rule.target_name
                            .clone()
                            .or_else(|| rule.target_guild_id.clone())
                            .unwrap_or_default(),
                        text_with(
                            "tam_until",
                            &[(
                                "date",
                                &rule
                                    .expires_at
                                    .map(|date| day_and_time(&date, &zone))
                                    .unwrap_or_default()
                            )]
                        )
                    ),
                    delete_label: text_with("tam_delete_rule", &[("name", &rule.name)]),
                })
                .collect(),
            rules: rules.iter().map(|rule| shown_rule(rule, &here)).collect(),
            actions: actions(|action| action != "ROLE" && action != "TICKET"),
            wave_presets: [
                ("SOFT", "tam_preset_soft", "8 / 1 min", 8, 60),
                ("NORMAL", "tam_preset_normal", "5 / 2 min", 5, 120),
                ("STRICT", "tam_preset_strict", "3 / 5 min", 3, 300),
            ]
            .into_iter()
            .map(|(value, label, detail, count, seconds)| WavePreset {
                label: text(label),
                detail,
                body:
                    json!({ "wavePreset": value, "waveThreshold": count, "waveWindowSec": seconds })
                        .to_string(),
                active: if mode == "ADAPTIVE" {
                    text_of("wavePreset") == value
                } else {
                    threshold == Some(count) && window == Some(seconds)
                },
            })
            .collect(),
            block_hours: [0, 6, 24, 72, 168]
                .into_iter()
                .map(|hours: i64| Pick {
                    value: hours.to_string(),
                    label: if hours == 0 {
                        text("tam_wave_block_none")
                    } else {
                        minutes_written(hours * 60)
                    },
                    picked: number_of("waveBlockHours") == Some(hours),
                })
                .collect(),
            preset_on: !ticked.is_empty(),
            presets: PRESET_CATEGORIES
                .into_iter()
                .map(|(value, label, tags)| Preset {
                    value,
                    label: text(label),
                    tags,
                    ticked: ticked.iter().any(|tick| tick == value),
                })
                .collect(),
            preset_excluded: listed(&config, "presetExcluded").join(", "),
            shared_hint: text_with(
                "tam_shared_hint",
                &[("count", &answer.fleet_min_reporters.max(1).to_string())],
            ),
            channels: channel_picks,
            exempt_roles: listed(&config, "exemptRoleIds"),
            roles,
            more_events: if events.has_more && shown_events < MOST_EVENTS {
                format!("{here}?events={}", shown_events + EVENTS_PAGE)
            } else {
                String::new()
            },
            events: events
                .events
                .into_iter()
                .map(|event| {
                    let (status, tone) = status_of(&event.status);
                    ShownEvent {
                        user: event.user_tag.unwrap_or_else(|| event.user_id.clone()),
                        profile: link_to(id, &format!("/members/{}", event.user_id)),
                        tag: event.tag.unwrap_or_else(|| "?".to_string()),
                        trigger: trigger_label(&event.trigger),
                        action: action_label(&event.action),
                        pending: match (event.status.as_str(), event.due_at, event.escalate_action)
                        {
                            ("PENDING", Some(due), Some(next)) => text_with(
                                "tam_pending_until",
                                &[
                                    ("action", &action_label(&next)),
                                    ("date", &day_and_time(&due, &zone)),
                                ],
                            ),
                            _ => String::new(),
                        },
                        when: day_and_time(&event.created_at, &zone),
                        status,
                        tone,
                        id: event.id,
                    }
                })
                .collect(),
            waves: answer
                .waves
                .into_iter()
                .map(|wave| ShownWave {
                    kind: text_with(
                        if wave.kind == "ARRIVALS" {
                            "tam_wave_arrivals"
                        } else {
                            "tam_wave_adopt"
                        },
                        &[("count", &wave.user_ids.len().to_string())],
                    ),
                    tag: wave.tag.unwrap_or_else(|| "?".to_string()),
                    status: text(match wave.status.as_str() {
                        "OPEN" => "tam_wave_status_open",
                        "SANCTIONED" => "tam_wave_status_sanctioned",
                        "IGNORED" => "tam_wave_status_ignored",
                        _ => "tam_wave_status_blocked",
                    }),
                    when: day_and_time(&wave.created_at, &zone),
                    id: wave.id,
                })
                .collect(),
            wizard,
            scan_texts: scan_texts(),
            config: Value::Object(config),
        }
    });
    let page = TagsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        content,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "tags", &page).await)
}

fn shown_rule(rule: &Rule, here: &str) -> ShownRule {
    let is_server = rule.target_type == "SERVER";
    let target = if is_server {
        rule.target_name
            .clone()
            .or_else(|| rule.target_guild_id.clone())
            .unwrap_or_default()
    } else {
        let mode = text(match rule.match_mode.as_str() {
            "REGEX" => "tam_wiz_match_regex",
            "CONTAINS" => "tam_wiz_match_contains",
            _ => "tam_wiz_match_exact",
        });
        format!(
            "{} · {}",
            rule.pattern.clone().unwrap_or_default(),
            mode.to_lowercase()
        )
    };
    let escalation = match (&rule.escalate_action, rule.escalate_after_min) {
        (Some(action), Some(after)) if after > 0 => text_with(
            "tam_badge_escalate",
            &[
                ("action", &action_label(action)),
                ("delay", &minutes_written(after)),
            ],
        ),
        _ => String::new(),
    };
    ShownRule {
        id: rule.id.clone(),
        name: rule.name.clone(),
        icon_url: rule.target_icon.clone().filter(|_| is_server),
        icon: if is_server { "globe" } else { "tag" },
        target,
        enabled: rule.enabled,
        allowed: rule.effect == "ALLOW",
        action: action_text(&rule.action, rule.duration_min),
        escalation,
        fleet: if rule.fleet_blocks > 1 {
            text_with(
                "tam_fleet_blocks",
                &[("count", &rule.fleet_blocks.to_string())],
            )
        } else {
            String::new()
        },
        edit: format!("{here}?rule={}", rule.id),
        deleted: text_with("tam_rule_deleted", &[("name", &rule.name)]),
        delete_label: text_with("tam_delete_rule", &[("name", &rule.name)]),
    }
}

/// The templates: the first four fill the assistant, the others save at once.
fn templates(here: &str) -> Vec<Template> {
    let opens = |template: &str| format!("{here}?rule=new&template={template}");
    let saves = |body: Value| body.to_string();
    vec![
        Template {
            icon: "ticket",
            title: text("tam_tpl_soft"),
            description: text("tam_tpl_soft_desc"),
            href: opens("soft"),
            body: String::new(),
        },
        Template {
            icon: "ban",
            title: text("tam_tpl_ban"),
            description: text("tam_tpl_ban_desc"),
            href: opens("ban"),
            body: String::new(),
        },
        Template {
            icon: "tag",
            title: text("tam_tpl_text"),
            description: text("tam_tpl_text_desc"),
            href: opens("text"),
            body: String::new(),
        },
        Template {
            icon: "shield-check",
            title: text("tam_tpl_friends"),
            description: text("tam_tpl_friends_desc"),
            href: opens("friends"),
            body: String::new(),
        },
        Template {
            icon: "zap",
            title: text("tam_tpl_wave"),
            description: text("tam_tpl_wave_desc"),
            href: String::new(),
            body: saves(
                json!({ "enabled": true, "waveEnabled": true, "waveMode": "ADAPTIVE", "wavePreset": "NORMAL", "waveAction": "JAIL", "waveBlockHours": 24, "waveReportFleet": true }),
            ),
        },
        Template {
            icon: "globe",
            title: text("tam_tpl_shared"),
            description: text("tam_tpl_shared_desc"),
            href: String::new(),
            body: saves(
                json!({ "enabled": true, "sharedListEnabled": true, "sharedListAction": "JAIL" }),
            ),
        },
        Template {
            icon: "shield",
            title: text("tam_tpl_mine"),
            description: text("tam_tpl_mine_desc"),
            href: String::new(),
            body: saves(
                json!({ "enabled": true, "impersonationEnabled": true, "impersonationAction": "JAIL" }),
            ),
        },
        Template {
            icon: "hourglass",
            title: text("tam_tpl_young"),
            description: text("tam_tpl_young_desc"),
            href: String::new(),
            body: saves(
                json!({ "enabled": true, "newAccountEnabled": true, "newAccountDays": 7, "newAccountAction": "ALERT" }),
            ),
        },
    ]
}

/// What the scripts say: the scan of the server and the assistant.
fn scan_texts() -> String {
    let names = [
        "tam_wiz_prev_scanned",
        "tam_wiz_prev_with_tag",
        "tam_wiz_prev_matching",
        "tam_wiz_prev_none",
        "tam_wiz_prev_failed",
        "tam_wiz_prev_more",
        "tam_wiz_prev_allow_note",
        "tam_wiz_prev_block_note",
        "tam_wiz_previewing",
        "tam_scan_none",
        "tam_scan_test_note",
        "tam_scan_confirm_title",
        "tam_scan_confirm_desc",
        "tam_scan_started",
        "tam_wiz_searching",
        "tam_wiz_search_empty",
        "tam_wiz_search_none_here",
        "tam_wiz_search_results",
        "tam_wiz_search_default",
        "tam_wiz_unlisted_name",
        "tam_wiz_unlisted_hint",
        "tam_wiz_holders",
        "tam_wiz_no_holders",
        "tam_fleet_blocks",
        "cns_bc_ok_quote",
        "tam_wiz_bulk_hint",
        "tam_wiz_bulk_too_long",
        "tam_wiz_bulk_too_many",
        "tam_wiz_bulk_created",
        "tam_wiz_bulk_partial",
        "tam_wiz_name_allow",
        "tam_wiz_name_block",
        "tam_wiz_summary_allow",
        "tam_wiz_summary_block",
        "tam_wiz_summary_escalate",
        "tam_wiz_pattern_too_long",
        "tam_wiz_need_target",
        "tam_wiz_need_role",
        "tam_wiz_created",
        "tam_wiz_updated",
    ];
    let mut said: Map<String, Value> = names
        .iter()
        .map(|name| ((*name).to_string(), Value::String(text(name))))
        .collect();
    for (value, label, _) in labels::ACTIONS {
        said.insert(format!("action_{value}"), Value::String(text(label)));
    }
    for trigger in [
        "JOIN",
        "TAG_CHANGE",
        "RESCAN",
        "WAVE",
        "NEW_ACCOUNT",
        "MASS_ADOPT",
        "IMPERSONATION",
        "SHARED_LIST",
        "PRESET_LIST",
        "ALLOWLIST",
        "ESCALATION",
    ] {
        said.insert(
            format!("trigger_{trigger}"),
            Value::String(trigger_label(trigger)),
        );
    }
    Value::Object(said).to_string()
}

/// The server `asked` names, as Kotbo knows it; without its name if it doesn't.
async fn aimed_at(visit: &Visit, asked: Option<&str>) -> Option<Target> {
    let id = asked.filter(|id| is_discord_id(id))?;
    let found = read_answer::<FoundServers>(async {
        let path = format!("/tag-automod/search?q={id}");
        tag_automod::servers::read_found(
            visit.engine(),
            Own(visit.member.clone()),
            query_in(&path)?,
        )
        .await
    })
    .await
    .unwrap_or_default();
    let known = found
        .servers
        .into_iter()
        .find(|server| server.guild_id == id);
    Some(known.unwrap_or_else(|| Target {
        guild_id: id.to_string(),
        ..Target::default()
    }))
}
