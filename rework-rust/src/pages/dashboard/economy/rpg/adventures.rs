//! What happens to a player at the end of a journey. A server changes the events
//! every server has by making its own version of them.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Known,
    titles::{self, Title},
};
use crate::guild::economy::adventure_events;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    discord_text::{Piece, pieces},
    emojis::Emojis,
    form_choices::Choice,
    translated_texts::{signed, text, text_with},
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
#[derive(Clone, Deserialize, Serialize)]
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
pub struct AdventuresTab {
    events: Vec<Card>,
    form: Option<Form>,
}

#[derive(Serialize)]
struct Card {
    emoji: Vec<Piece>,
    title: String,
    origin: String,
    description: String,
    choices: Vec<Row>,
    is_on: bool,
    /// Turns it on or off, once `/on` or `/off` follows; `None` when deleting it does.
    switches: Option<String>,
    edit: String,
    edit_label: String,
    /// `None` for those every server has.
    delete: Option<Delete>,
}

#[derive(Serialize)]
struct Delete {
    address: String,
    label: String,
    icon: &'static str,
    question: String,
    confirm_label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Row {
    text: String,
    effects: Vec<String>,
    title: Option<Given>,
}

#[derive(Serialize)]
struct Given {
    name: String,
    color: String,
}

#[derive(Serialize)]
struct Form {
    heading: String,
    saves: String,
    /// Gives one more line.
    adds: String,
    kept: String,
    title: String,
    /// It is what replaces the original.
    is_title_locked: bool,
    emoji: String,
    description: String,
    choices: Vec<Outcome>,
    choices_label: String,
    titles: Vec<Choice>,
    no_title: String,
    limits: Limits,
    emojis: Emojis,
}

impl AdventuresTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let (answer, titles) = tokio::join!(
            read_answer::<Answer>(adventure_events::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
            titles::saved(known.visit),
        );
        let Answer { mut events, limits } = answer?;
        events.sort_by_cached_key(|event| (event.is_shipped(), event.title.to_lowercase()));
        let edited = known
            .asked
            .edit
            .as_deref()
            .and_then(|id| events.iter().find(|event| event.id == id));
        let is_written = known.may_manage && (edited.is_some() || known.asked.new.is_some());
        Some(Self {
            form: is_written.then(|| Form::of(edited, &titles, limits, known)),
            events: events
                .iter()
                .map(|event| Card::of(event, &titles, known))
                .collect(),
        })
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

impl Card {
    fn of(event: &Event, titles: &[Title], known: &Known) -> Self {
        let address = format!("{}/events/{}", known.home, event.id);
        let is_off = event.overrides_global && !event.enabled;
        Self {
            emoji: pieces(&event.emoji),
            title: event.title.clone(),
            origin: text(event.origin()),
            description: event.description.clone(),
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
            delete: (!event.is_shipped()).then(|| Delete::of(event, &address)),
        }
    }
}

impl Delete {
    fn of(event: &Event, address: &str) -> Self {
        let address = format!("{address}/delete");
        if event.overrides_global {
            Self {
                address,
                label: text("eco_events_restore_btn"),
                icon: "rotate-ccw",
                question: format!(
                    "{}\n\n{}",
                    text("eco_events_restore_confirm"),
                    text("eco_events_restore_confirm_desc")
                ),
                confirm_label: text("eco_events_restore_btn"),
                tone: "warning",
            }
        } else {
            Self {
                address,
                label: text("eco_events_delete_btn"),
                icon: "trash-2",
                question: text_with("eco_events_delete_confirm", &[("title", &event.title)]),
                confirm_label: text("common_delete"),
                tone: "danger",
            }
        }
    }
}

impl Row {
    fn of(choice: &Outcome, titles: &[Title]) -> Self {
        let mut effects: Vec<String> = [
            (choice.hp_effect, text("eco_events_unit_hp")),
            (choice.coin_effect, text("eco_events_unit_coins")),
            (choice.xp_effect, "XP".to_owned()),
        ]
        .into_iter()
        .filter(|(value, _)| *value != 0)
        .map(|(value, unit)| format!("{} {unit}", signed(value)))
        .collect();
        if choice.min_level > 1 {
            effects.push(text_with(
                "eco_events_min_level",
                &[("level", &choice.min_level.to_string())],
            ));
        }
        let given = |id: &str| titles.iter().find(|title| title.id == id);
        Self {
            text: choice.text.clone(),
            effects,
            title: choice
                .title_id
                .as_deref()
                .and_then(given)
                .map(|title| Given {
                    name: title.name.clone(),
                    color: title.color.clone(),
                }),
        }
    }
}

impl Form {
    fn of(edited: Option<&Event>, titles: &[Title], limits: Limits, known: &Known) -> Self {
        let mut kept = json!({});
        if let Some(event) = edited {
            kept["id"] = json!(event.id);
            // The field is off when it is locked, and isn't sent.
            kept["title"] = json!(event.title);
        }
        Self {
            heading: text(if edited.is_some() {
                "eco_events_modal_edit"
            } else {
                "eco_events_modal_new"
            }),
            saves: format!("{}/events/save", known.home),
            adds: known.adds("events", edited.map(|event| event.id.as_str())),
            kept: kept.to_string(),
            title: edited.map(|event| event.title.clone()).unwrap_or_default(),
            is_title_locked: edited
                .is_some_and(|event| event.is_shipped() || event.overrides_global),
            emoji: edited.map_or_else(|| "🌲".to_owned(), |event| event.emoji.clone()),
            description: edited
                .map(|event| event.description.clone())
                .unwrap_or_default(),
            choices: edited.map_or_else(Vec::new, |event| event.choices.clone()),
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
