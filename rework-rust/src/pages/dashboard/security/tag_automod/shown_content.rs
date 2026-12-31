//! The settings, the rules and the journal of the tags, as the page shows them.
use runique::{
    chrono_tz::Tz,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use super::{
    Asked,
    bot_answers::{Answer, Events, Rule},
    labels::{self, Action, actions},
    offered_choices::{alert_channels, block_hours, offered_roles, presets, wave_presets},
    page_content::{EVENTS_PAGE, MOST_EVENTS},
    shown_events::{ShownEvent, ShownWave, events_hint, shown_events, shown_waves, wave_blocks},
    shown_rules::{ShownRule, shown_rule},
    templates::{Preset, Templates, WaveBlock, WavePreset, templates},
    wizard::{Target, Wizard},
};
use dashboard_frame::visit::member_visit::Visit;
use guild_automod::formulaires::tag_sanctions::is_for_detections;
use page_settings_cards::{is_on, listed};
use tools::{
    forms::form_choices::{Choice, SelectOption},
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct Content {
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
pub(super) struct Around<'a> {
    pub(super) visit: &'a Visit,
    pub(super) asked: &'a Asked,
    pub(super) here: &'a str,
    pub(super) zone: &'a Tz,
    pub(super) may_manage: bool,
    pub(super) events_asked: u32,
    pub(super) events: Option<Events>,
    pub(super) channels: Option<Vec<Choice>>,
    pub(super) roles: Option<Vec<Choice>>,
    pub(super) target: Option<Target>,
}

pub(super) fn content_of(answer: Answer, around: Around<'_>) -> Content {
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
    let alert = config.get("alertChannelId").and_then(Value::as_str);
    let channels = alert_channels(around.channels.unwrap_or_default(), alert);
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
        wave_blocks: wave_blocks(wave_rules, zone),
        rules: rules
            .into_iter()
            .map(|rule| shown_rule(rule, here))
            .collect(),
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
