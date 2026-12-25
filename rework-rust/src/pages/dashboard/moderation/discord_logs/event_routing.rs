//! Where the bot writes what happens: a channel for everything, then one for each
//! kind of event, or none.
use runique::{http::request::Request as Page, prelude::*};

use super::event_catalog::{CATEGORIES, Category, Event, Nature};
use dashboard_frame::{
    people::role_rights::RoleRights,
    visit::{member_visit::Visit, server_choices},
};
use entities_servers::guild;
use guild_discord_logs::{
    self as discord_logs,
    formulaires::{EventRouting as RoutingForm, LogPlaces},
};
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, channel_name, with_missing_choices},
    writing::translated_texts::{text, text_with},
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
    /// The usual channel, and those left out.
    form: LogPlaces,
    action: String,
    /// Asked before one of the two forms is sent, once the other has edits.
    unsaved: String,
    channels: Vec<Choice>,
    rights: Option<RoleRights>,
    /// `None` when nothing answers.
    events: Option<EventRouting>,
}

#[derive(Serialize)]
struct EventRouting {
    /// Its token and its name: the page draws the fields.
    form: RoutingForm,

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
}

/// Where the logs go, of those the server has.
struct Places {
    usual: Option<String>,
    ignored: Vec<String>,
    channels: Vec<Choice>,
    /// The voice ones too.
    ignorable: Vec<Choice>,
    /// The name of a channel that is no more.
    gone: String,
}

impl Places {
    async fn of(request: &Page, visit: &Visit) -> Result<(Self, Option<guild::Model>), DbErr> {
        let row = guild::Entity::find_by_id(visit.guild_id()).one(request.db());
        let (row, channels, voice) = tokio::join!(
            row,
            server_choices::writable_channels(visit),
            server_choices::voice_channels(visit),
        );
        let row = row?;
        let gone = if channels.is_some() {
            text("lg_unknown_channel")
        } else {
            String::new()
        };
        let usual = row
            .as_ref()
            .and_then(|row| row.log_channel_id.clone())
            .filter(|channel| !channel.is_empty());
        let ignored = row
            .as_ref()
            .and_then(|row| row.log_ignored_channel_ids.clone())
            .unwrap_or_default();
        let saved: Vec<_> = ignored.iter().cloned().map(Some).collect();
        let channels = with_missing_choices(channels.unwrap_or_default(), &[&usual], &gone);
        let mut ignorable = channels.clone();
        ignorable.extend(voice.unwrap_or_default());
        let places = Self {
            ignorable: with_missing_choices(ignorable, &saved.iter().collect::<Vec<_>>(), &gone),
            usual,
            ignored,
            channels,
            gone,
        };
        Ok((places, row))
    }

    /// The form as it was sent, or else as it was last saved.
    fn form(&self, request: &Page, row: Option<&guild::Model>) -> LogPlaces {
        let mut form = match row {
            Some(row) => LogPlaces::from_model(request, LogPlaces::NAME, row),
            None => request.form(LogPlaces::NAME),
        };
        let named = |choices: &[Choice]| {
            let pairs = choices.iter().map(|c| (c.id.clone(), c.name.clone()));
            pairs.collect::<Vec<_>>()
        };
        form.offer(named(&self.channels), named(&self.ignorable));
        if !form.is_submitted() {
            form.add_value(LogPlaces::IGNORED, &self.ignored.join(","));
        }
        form
    }
}

/// The channels the member sent.
pub async fn sent_places(request: &Page, visit: &Visit) -> Result<LogPlaces, DbErr> {
    let (places, row) = Places::of(request, visit).await?;
    Ok(places.form(request, row.as_ref()))
}

impl Publication {
    /// `sent`: the channels, when they were refused.
    pub async fn ask(
        visit: &Visit,
        request: &Page,
        address: String,
        is_admin: bool,
        sent: Option<LogPlaces>,
    ) -> Result<Self, DbErr> {
        let rights = async {
            if is_admin {
                RoleRights::ask(visit, super::MODULE).await
            } else {
                None
            }
        };
        let (answer, places, rights) = tokio::join!(
            read_answer::<Answer>(discord_logs::read(visit.engine(), visit.member.clone())),
            Places::of(request, visit),
            rights,
        );
        let (places, row) = places?;
        let form = sent.unwrap_or_else(|| places.form(request, row.as_ref()));
        Ok(Self {
            events: answer.map(|answer| {
                let form = request.form(RoutingForm::NAME);
                let usual = places.usual.as_deref();
                EventRouting::of(form, &answer, usual, &places.channels, &places.gone)
            }),
            form,
            action: address,
            unsaved: text_with("banner_unsaved_desc", &[("page", &text("lg_page_title"))]),
            channels: places.channels,
            rights,
        })
    }
}

impl EventRouting {
    fn of(
        form: RoutingForm,
        answer: &Answer,
        usual: Option<&str>,
        channels: &[Choice],
        gone: &str,
    ) -> Self {
        Self {
            form,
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
                    with_missing_choices(known.cloned().collect(), &[&own], gone)
                })
                .collect(),
            module_note: of_module
                .map(|id| text_with("lg_route_module", &[("channel", &name(id))])),
            has_fallback: of_module.or(usual).is_some(),
            test_label: text_with("lg_test_label", &[("event", &label)]),
            channel: own.unwrap_or_default(),
            label,
            description,
        }
    }
}
