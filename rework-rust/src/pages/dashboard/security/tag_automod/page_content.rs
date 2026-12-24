//! What the page shows of the tags.
use chrono_tz::Tz;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use super::{
    Asked, MODULE, PARTS, TAB, TEMPLATE,
    bot_answers::{Answer, Events, Rule},
    labels,
    shown_events::{ShownEvent, ShownWave, events_hint, shown_events, shown_waves, wave_blocks},
    shown_rules::{ShownRule, aimed_at, shown_rule},
    templates::{PRESET_CATEGORIES, Preset, Templates, WaveBlock, WavePreset, templates},
    texts::TEXTS,
};
use crate::{
    labels::{Action, actions, minutes_written},
    settings::WAVE_PRESETS,
    wizard::{Target, Wizard},
};
use base::common::web::response::Failure;
use guild_automod::{
    formulaires::{TagAutomodSettings, TagRule, tag_sanctions::is_for_detections},
    tag_automod::{self, events},
};
use guild_core::access::Own;
use page_settings_cards::{Config, is_on, listed};
use pages_core::dashboard::shared::forms::form_choices::SelectOption;
use pages_core::dashboard::{
    layout::page_frame,
    security::{
        answers::blank,
        filter_tabs::{FILTERS, filter_page, filter_tabs},
    },
    shared::{
        answers::route_answers::{query_in, read_answer},
        figures::measures::PageTab,
        forms::{
            form_choices::{self, Choice, with_missing_choices},
            htmx_forms::is_from_htmx,
        },
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};

/// The journal, by pages of this many; the bot gives 100 at most.
const EVENTS_PAGE: u32 = 20;

const MOST_EVENTS: u32 = 100;

/// What `pages/dashboard/security/tag_automod.html` shows.
#[derive(Serialize)]
struct TagsPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    /// The page, under which its forms are sent.
    here: String,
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
    block_hours: Vec<SelectOption>,
    preset_on: bool,
    presets: Vec<Preset>,
    preset_excluded: String,
    shared_hint: String,
    has_allow_rule: bool,
    add_allowed: String,
    channels: Vec<SelectOption>,
    roles: Vec<Choice>,
    exempt_roles: Vec<String>,
    events: Vec<ShownEvent>,
    more_events: String,
    waves: Vec<ShownWave>,
    wizard: Option<Wizard>,
    script_texts: String,
}

/// A text and what it says beneath.
#[derive(Serialize)]
struct Shown {
    title: String,
    description: String,
}

/// The page, or its parts for htmx.
pub(super) async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    asked: Asked,
) -> Result<Response, Failure> {
    let shown_events = asked
        .events
        .unwrap_or(EVENTS_PAGE)
        .clamp(EVENTS_PAGE, MOST_EVENTS);
    let events_path = format!("/tag-automod/events?limit={shown_events}");
    let (shell, answer, events, channels, roles, zone, target) = tokio::join!(
        page_frame::load(engine, &visit.member, FILTERS),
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
        form_choices::text_channels(visit),
        form_choices::roles(visit),
        visit.timezone(engine),
        aimed_at(visit, asked.server.as_deref()),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let here = filter_page(id, TAB);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let content = answer.map(|answer| {
        content_of(
            answer,
            Around {
                visit,
                asked: &asked,
                here: &here,
                zone: &zone,
                may_manage,
                events_asked: shown_events,
                events,
                channels,
                roles,
                target,
            },
        )
    });
    let page = TagsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        here,
        content,
        text: texts(TEXTS),
    };
    let settings_form = blank::<TagAutomodSettings>(&request, TagAutomodSettings::NAME);
    request.context.insert("settings_form", &settings_form);
    let rule_form = blank::<TagRule>(&request, TagRule::NAME);
    request.context.insert("rule_form", &rule_form);
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "tags", &page))
}

/// What the script of the assistant says.
fn script_texts() -> String {
    let names = [
        "tam_wiz_bulk_hint",
        "tam_wiz_bulk_too_long",
        "tam_wiz_bulk_too_many",
        "cns_bc_ok_quote",
        "tam_wiz_name_allow",
        "tam_wiz_name_block",
        "tam_wiz_summary_allow",
        "tam_wiz_summary_block",
        "tam_wiz_summary_escalate",
        "tam_wiz_pattern_too_long",
        "tam_wiz_need_target",
        "tam_wiz_need_role",
    ];
    let mut said: Map<String, Value> = names
        .iter()
        .map(|name| ((*name).to_string(), Value::String(text(name))))
        .collect();
    for (value, label, _) in labels::ACTIONS {
        said.insert(format!("action_{value}"), Value::String(text(label)));
    }
    Value::Object(said).to_string()
}

/// What the content reads beside the answer of the bot.
struct Around<'a> {
    visit: &'a Visit,
    asked: &'a Asked,
    here: &'a str,
    zone: &'a Tz,
    may_manage: bool,

    events_asked: u32,
    events: Option<Events>,
    channels: Option<Vec<Choice>>,
    roles: Option<Vec<Choice>>,
    target: Option<Target>,
}

fn content_of(answer: Answer, around: Around<'_>) -> Content {
    let Around {
        visit,
        asked,
        here,
        zone,
        events_asked,
        ..
    } = around;
    let config = answer.config;
    let (rules, wave_rules): (Vec<Rule>, Vec<Rule>) = answer
        .rules
        .into_iter()
        .partition(|rule| rule.source != "WAVE");
    let is_new = !answer.configured && rules.is_empty() && wave_rules.is_empty();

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
    let templates = (is_new || asked.templates.is_some()).then(|| offered_templates(is_new, here));

    let ticked = listed(&config, "presetCategories");
    let alert = config
        .get("alertChannelId")
        .and_then(Value::as_str)
        .map(str::to_string);
    let channels = alert_channels(around.channels.unwrap_or_default(), &alert);
    let roles = offered_roles(around.roles.unwrap_or_default());
    let events = around.events.unwrap_or_default();
    let wizard = wizard_rule.map(|editing| {
        Wizard::of(
            editing,
            asked.template.as_deref(),
            around.target,
            answer.jail_configured,
            &roles,
            here,
        )
    });
    Content {
        may_manage: around.may_manage,
        state: Shown {
            title: text(state.0),
            description: text(state.1),
        },
        own_tag: answer.own_tag,
        own_badge_url: answer.own_badge_url,
        other_tags: answer.stats.members_with_other_tag,
        events7d: answer.stats.events7d,
        events_hint: events_hint(&answer.stats),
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
        wave_blocks: wave_blocks(&wave_rules, zone),
        rules: rules.iter().map(|rule| shown_rule(rule, here)).collect(),
        actions: actions(is_for_detections),
        wave_presets: wave_presets(&config),
        block_hours: block_hours(&config),
        preset_on: !ticked.is_empty(),
        presets: presets(&ticked),
        preset_excluded: listed(&config, "presetExcluded").join(", "),
        shared_hint: text_with(
            "tam_shared_hint",
            &[("count", &answer.fleet_min_reporters.max(1).to_string())],
        ),
        channels,
        exempt_roles: listed(&config, "exemptRoleIds"),
        roles,
        more_events: if events.has_more && events_asked < MOST_EVENTS {
            format!("{here}?events={}", events_asked + EVENTS_PAGE)
        } else {
            String::new()
        },
        events: shown_events(events.events, visit.guild_id(), zone),
        waves: shown_waves(answer.waves, zone),
        wizard,
        script_texts: script_texts(),
        config: Value::Object(config),
    }
}

fn number_of(config: &Config, name: &str) -> Option<i64> {
    config.get(name).and_then(Value::as_i64)
}

fn offered_templates(is_new: bool, here: &str) -> Templates {
    Templates {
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
        list: templates(here),
    }
}

/// The channel of the alerts, and those it may move to.
fn alert_channels(channels: Vec<Choice>, alert: &Option<String>) -> Vec<SelectOption> {
    let channels = with_missing_choices(channels, &[alert], "");
    let mut channel_picks = vec![SelectOption {
        value: String::new(),
        label: text("tam_alert_channel_ph"),
        picked: alert.is_none(),
    }];
    channel_picks.extend(channels.iter().map(|channel| SelectOption {
        picked: Some(&channel.id) == alert.as_ref(),
        value: channel.id.clone(),
        label: channel.name.clone(),
    }));
    channel_picks
}

fn offered_roles(roles: Vec<Choice>) -> Vec<Choice> {
    roles
        .into_iter()
        .filter(|role| role.name != "@@everyone" && role.name != "@everyone")
        .map(|role| Choice {
            name: role.name.trim_start_matches('@').to_string(),
            id: role.id,
        })
        .collect()
}

fn wave_presets(config: &Config) -> Vec<WavePreset> {
    let text_of = |name: &str| config.get(name).and_then(Value::as_str).unwrap_or_default();
    let mode = text_of("waveMode");
    let threshold = number_of(config, "waveThreshold");
    let window = number_of(config, "waveWindowSec");
    WAVE_PRESETS
        .into_iter()
        .map(|(value, label, detail, count, seconds)| WavePreset {
            label: text(label),
            detail,
            value,
            active: if mode == "ADAPTIVE" {
                text_of("wavePreset") == value
            } else {
                threshold == Some(i64::from(count)) && window == Some(i64::from(seconds))
            },
        })
        .collect()
}

fn block_hours(config: &Config) -> Vec<SelectOption> {
    TagAutomodSettings::BLOCK_HOURS
        .into_iter()
        .map(|hours| SelectOption {
            value: hours.to_string(),
            label: if hours == 0 {
                text("tam_wave_block_none")
            } else {
                minutes_written(hours * 60)
            },
            picked: number_of(config, "waveBlockHours") == Some(hours),
        })
        .collect()
}

fn presets(ticked: &[String]) -> Vec<Preset> {
    PRESET_CATEGORIES
        .into_iter()
        .map(|(value, label, tags)| Preset {
            value,
            label: text(label),
            tags,
            ticked: ticked.iter().any(|tick| tick == value),
        })
        .collect()
}
