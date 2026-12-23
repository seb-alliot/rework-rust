//! Where the bot writes what happens: a channel for everything, then one for each
//! kind of event, or none.
use runique::prelude::*;

use super::event_catalog::{CATEGORIES, Category, Event, Nature};
use crate::guild::discord_logs;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame::Overview,
    shared::{
        form_choices::{self, Choice, channel_name, keeping},
        member_visit::Visit,
        role_rights::RoleRights,
        translated_texts::{text, text_with},
    },
};

/// `/logs/event-configs`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    configs: Vec<Saved>,
    /// The channels the modules chose on their own: they go first.
    #[serde(default)]
    module_channels: HashMap<String, Option<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    event_type: String,
    enabled: bool,
    channel_id: Option<String>,
}

#[derive(Serialize)]
pub struct Publication {
    default_channel: String,
    ignored: Vec<String>,
    channels: Vec<Choice>,
    /// The voice ones too.
    ignorable: Vec<Choice>,
    rights: Option<RoleRights>,
    /// `None` when the bot doesn't answer.
    events: Option<EventRouting>,
}

#[derive(Serialize)]
struct EventRouting {
    /// `{on}`, `{total}` and `{n}` are filled in the browser, as the member
    /// changes the settings.
    summary: String,
    dedicated: String,
    /// What a kind of event without a channel of its own follows.
    usual: String,
    groups: Vec<Group>,
}

#[derive(Serialize)]
struct Group {
    label: String,
    icon: &'static str,
    count: String,
    events: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    kind: &'static str,
    label: String,
    description: String,
    /// What the search looks into.
    words: String,
    is_on: bool,
    is_interactive: bool,
    is_native: bool,
    channel: String,
    /// The saved channel alone: `event_routing.js` adds the others.
    options: Vec<Choice>,
    /// The module's own channel wins over the one chosen here.
    module_note: Option<String>,
    /// Something is written even without a channel of its own.
    has_fallback: bool,
    test_label: String,
    test_sent: String,
}

impl Publication {
    /// `None` when nothing answers.
    pub async fn ask(visit: &Visit, state: &Overview, is_admin: bool) -> Option<Self> {
        let rights = async {
            if is_admin {
                RoleRights::ask(visit, super::MODULE).await
            } else {
                None
            }
        };
        let (answer, channels, voice, rights) = tokio::join!(
            read_answer::<Answer>(discord_logs::read(visit.engine(), visit.member.clone())),
            form_choices::writable_channels(visit),
            form_choices::voice_channels(visit),
            rights,
        );
        let gone = if channels.is_some() {
            text("lg_unknown_channel")
        } else {
            String::new()
        };
        let default_channel =
            Some(state.log_channel_id.clone()).filter(|channel| !channel.is_empty());
        let ignored = state.log_ignored_channel_ids.clone();
        let saved: Vec<_> = ignored.iter().cloned().map(Some).collect();
        let channels = keeping(channels.unwrap_or_default(), &[&default_channel], &gone);
        let mut ignorable = channels.clone();
        ignorable.extend(voice.unwrap_or_default());
        Some(Self {
            events: answer.map(|answer| {
                EventRouting::of(&answer, default_channel.as_deref(), &channels, &gone)
            }),
            default_channel: default_channel.unwrap_or_default(),
            ignorable: keeping(ignorable, &saved.iter().collect::<Vec<_>>(), &gone),
            ignored,
            channels,
            rights,
        })
    }
}

impl EventRouting {
    fn of(answer: &Answer, usual: Option<&str>, channels: &[Choice], gone: &str) -> Self {
        Self {
            summary: text("lg_routing_summary"),
            dedicated: text("lg_routing_dedicated"),
            usual: match usual {
                Some(id) => text_with(
                    "lg_default_channel_named",
                    &[("channel", &channel_name(id, channels))],
                ),
                None => text("lg_default_channel_unset"),
            },
            groups: CATEGORIES
                .iter()
                .map(|category| Group::of(category, answer, usual, channels, gone))
                .collect(),
        }
    }
}

impl Group {
    fn of(
        category: &Category,
        answer: &Answer,
        usual: Option<&str>,
        channels: &[Choice],
        gone: &str,
    ) -> Self {
        let label = text(category.label);
        Self {
            events: category
                .events
                .iter()
                .map(|event| Row::of(event, &label, answer, usual, channels, gone))
                .collect(),
            label,
            icon: category.icon,
            count: text("lg_cat_count"),
        }
    }
}

impl Row {
    fn of(
        event: &Event,
        category: &str,
        answer: &Answer,
        usual: Option<&str>,
        channels: &[Choice],
        gone: &str,
    ) -> Self {
        let saved = answer
            .configs
            .iter()
            .find(|saved| saved.event_type == event.kind);
        let own = saved
            .and_then(|saved| saved.channel_id.clone())
            .filter(|channel| !channel.is_empty());
        let of_module = answer
            .module_channels
            .get(event.kind)
            .and_then(Option::as_deref)
            .filter(|channel| !channel.is_empty());
        let label = text(event.label);
        let description = text(&format!("{}_d", event.label));
        let name = |id: &str| channel_name(id, channels);
        // In the order the bot follows (`routeLogEvent`).
        let reached = of_module.or(own.as_deref()).or(usual);
        Self {
            kind: event.kind,
            words: format!("{label} {description} {category} {}", event.kind),
            // Without a line, the bot writes it in the usual channel.
            is_on: saved.is_none_or(|saved| saved.enabled),
            is_interactive: event.nature == Nature::Interactive,
            is_native: event.nature == Nature::Native,
            options: own
                .iter()
                .flat_map(|id| {
                    let known = channels.iter().filter(|choice| choice.id == *id);
                    keeping(known.cloned().collect(), &[&own], gone)
                })
                .collect(),
            module_note: of_module
                .map(|id| text_with("lg_route_module", &[("channel", &name(id))])),
            has_fallback: of_module.or(usual).is_some(),
            test_label: text_with("lg_test_label", &[("event", &label)]),
            test_sent: text_with(
                "lg_test_sent",
                &[("channel", &reached.map(name).unwrap_or_default())],
            ),
            channel: own.unwrap_or_default(),
            label,
            description,
        }
    }
}
