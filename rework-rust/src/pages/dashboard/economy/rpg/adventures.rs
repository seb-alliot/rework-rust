//! What happens to a player at the end of a journey. A server changes the events
//! every server has by making its own version of them.
use runique::prelude::*;

use super::{
    Known,
    kept::kept,
    titles::{self, Title, TitlesById},
};
use crate::deletion::Deletion;
use dashboard_frame::visit::member_visit::Visit;
use guild_economy::adventure::adventure_events;
use tools::{
    answers::route_answers::read_answer,
    discord::{
        discord_text::{Piece, pieces},
        emojis::Emojis,
    },
    forms::form_choices::Choice,
    writing::translated_texts::{signed, text, text_with},
};

const SHIPPED: &str = "GLOBAL";

/// `/economy/events`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    events: Vec<Event>,
    limits: Limits,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct Limits {
    title_max: i64,
    description_max: i64,
    choices_max: i64,
    choice_text_max: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    title: String,
    description: String,
    emoji: String,
    /// None once it is turned off.
    choices: Vec<Outcome>,
    scope: String,
    overrides_global: bool,
    enabled: bool,
}

/// A choice of the player, and what it does to them.
#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct Outcome {
    text: String,
    hp_effect: i64,
    coin_effect: i64,
    xp_effect: i64,
    min_level: i64,
    title_id: Option<String>,
}

#[derive(Serialize)]
pub struct AdventuresTab<'a> {
    events: Vec<Card<'a>>,
    form: Option<Form<'a>>,
}

#[derive(Serialize)]
struct Card<'a> {
    emoji: Vec<Piece>,
    title: &'a str,
    origin: String,
    description: &'a str,
    choices: Vec<Row<'a>>,
    is_on: bool,
    /// Turns it on or off, once `/on` or `/off` follows; `None` when deleting it does.
    switches: Option<String>,
    edit: String,
    edit_label: String,
    /// `None` for those every server has.
    delete: Option<Deletion>,
}

#[derive(Serialize)]
struct Row<'a> {
    text: &'a str,
    effects: Vec<String>,
    title: Option<Given<'a>>,
}

#[derive(Serialize)]
struct Given<'a> {
    name: &'a str,
    color: &'a str,
}

#[derive(Serialize)]
pub struct Form<'a> {
    heading: String,
    saves: String,
    /// Gives one more line.
    adds: String,
    kept: String,
    title: &'a str,
    /// It is what replaces the original.
    is_title_locked: bool,
    emoji: &'a str,
    description: &'a str,
    choices: &'a [Outcome],
    choices_label: String,
    titles: Vec<Choice>,
    no_title: String,
    limits: &'a Limits,
    emojis: Emojis,
}

/// What this tab reads.
pub struct Read {
    /// Those of the server first.
    events: Vec<Event>,
    limits: Limits,
    titles: Vec<Title>,
}

impl Read {
    pub async fn of(visit: &Visit) -> Option<Self> {
        let (answer, titles) = tokio::join!(
            read_answer::<Answer>(adventure_events::read(visit.engine(), visit.member.clone())),
            titles::saved_titles(visit),
        );
        let Answer { mut events, limits } = answer?;
        events.sort_by_cached_key(|event| (event.is_shipped(), event.title.to_lowercase()));
        Some(Self {
            events,
            limits,
            titles,
        })
    }

    /// The one the address asks for.
    pub fn form<'a>(&'a self, known: &Known) -> Option<Form<'a>> {
        let edited = known
            .asked
            .edit
            .as_deref()
            .and_then(|id| self.events.iter().find(|event| event.id == id));
        let is_written = known.may_manage && (edited.is_some() || known.asked.new.is_some());
        is_written.then(|| Form::of(edited, &self.titles, &self.limits, known))
    }
}

impl<'a> AdventuresTab<'a> {
    pub fn of(read: &'a Read, known: &Known) -> Self {
        let titles = titles::by_id(&read.titles);
        Self {
            form: read.form(known),
            events: read
                .events
                .iter()
                .map(|event| Card::of(event, &titles, known))
                .collect(),
        }
    }
}

impl Event {
    fn is_shipped(&self) -> bool {
        self.scope == SHIPPED
    }

    fn origin(&self) -> &'static str {
        match (self.is_shipped(), self.overrides_global, self.enabled) {
            (true, ..) => "eco_events_scope_global",
            (false, true, true) => "eco_events_scope_override",
            (false, true, false) => "eco_events_scope_disabled",
            (false, false, _) => "eco_events_scope_guild",
        }
    }
}

impl<'a> Card<'a> {
    fn of(event: &'a Event, titles: &TitlesById<'a>, known: &Known) -> Self {
        let address = format!("{}/events/{}", known.home, event.id);
        let is_off = event.overrides_global && !event.enabled;
        Self {
            emoji: pieces(&event.emoji),
            title: &event.title,
            origin: text(event.origin()),
            description: &event.description,
            choices: event
                .choices
                .iter()
                .map(|choice| Row::of(choice, titles))
                .collect(),
            is_on: event.enabled,
            switches: (event.is_shipped() || is_off).then(|| address.clone()),
            edit: format!("{}?edit={}", known.address, event.id),
            edit_label: text(if event.is_shipped() {
                "eco_events_customize_btn"
            } else {
                "eco_btn_edit"
            }),
            delete: (!event.is_shipped()).then(|| deletion(event, &address)),
        }
    }
}

fn deletion(event: &Event, address: &str) -> Deletion {
    let address = format!("{address}/delete");
    if event.overrides_global {
        Deletion::restoring(address, "eco_events")
    } else {
        let question = text_with("eco_events_delete_confirm", &[("title", &event.title)]);
        Deletion::of(address, "eco_events", question)
    }
}

impl<'a> Row<'a> {
    fn of(choice: &'a Outcome, titles: &TitlesById<'a>) -> Self {
        let mut effects: Vec<String> = [
            (choice.hp_effect, Some("eco_events_unit_hp")),
            (choice.coin_effect, Some("eco_events_unit_coins")),
            (choice.xp_effect, None),
        ]
        .into_iter()
        .filter(|(value, _)| *value != 0)
        .map(|(value, unit)| {
            let unit = unit.map_or_else(|| "XP".to_owned(), text);
            format!("{} {unit}", signed(value))
        })
        .collect();
        if choice.min_level > 1 {
            effects.push(text_with(
                "eco_events_min_level",
                &[("level", &choice.min_level.to_string())],
            ));
        }
        Self {
            text: &choice.text,
            effects,
            title: choice
                .title_id
                .as_deref()
                .and_then(|id| titles.get(id))
                .map(|title| Given {
                    name: &title.name,
                    color: &title.color,
                }),
        }
    }
}

/// The field is off when it is locked, and isn't sent.
#[derive(Serialize)]
struct KeptTitle<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
}

impl<'a> Form<'a> {
    fn of(edited: Option<&'a Event>, titles: &[Title], limits: &'a Limits, known: &Known) -> Self {
        let id = edited.map(|event| event.id.as_str());
        let title = edited.map(|event| event.title.as_str());
        Self {
            heading: text(if edited.is_some() {
                "eco_events_modal_edit"
            } else {
                "eco_events_modal_new"
            }),
            saves: format!("{}/events/save", known.home),
            adds: known.adds("events", id),
            kept: kept(id, KeptTitle { title }),
            title: title.unwrap_or_default(),
            is_title_locked: edited
                .is_some_and(|event| event.is_shipped() || event.overrides_global),
            emoji: edited.map_or("🌲", |event| &event.emoji),
            description: edited.map_or("", |event| &event.description),
            choices: edited.map_or(&[], |event| &event.choices),
            choices_label: text_with(
                "eco_events_choices_legend",
                &[("max", &limits.choices_max.to_string())],
            ),
            titles: titles::choices(titles),
            no_title: titles::none_picked(titles),
            limits,
            emojis: Emojis::of(known.visit.guild_id()),
        }
    }
}
