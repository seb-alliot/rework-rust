//! What happens on a journey: `/rpg/events/save`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/events`
//! (`guild::economy::adventure_changes::save_adventure_event`).
use std::ops::RangeInclusive;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
};

use crate::formulaires::{bad_request, general::role_playing::KEPT};
use base_web::response::Failure;
use base_writing::sent_values::{cut_text, length, number, text};
use entities_games::rpg_adventure_event::{self, ActiveModel};
use form_shared::page_form::{
    Field, List, PageForm,
    Sent::{Json, Number, Words},
    describe,
};

/// The list of lines of the form.
pub const CHOICES: &str = "choices";
/// Discord takes five buttons a row and eighty characters a label.
pub const MOST_CHOICES: usize = 5;
pub const LONGEST_CHOICE: usize = 80;
pub const LONGEST_EVENT_TITLE: usize = 100;
pub const LONGEST_EVENT: usize = 1000;
const LONGEST_EMOJI: usize = 64;
const USUAL_EMOJI: &str = "🌲";

const HEALTH: RangeInclusive<i32> = -1_000..=1_000;
const COINS: RangeInclusive<i32> = -100_000..=100_000;
const XP: RangeInclusive<i32> = 0..=100_000;
const LEVEL: RangeInclusive<i32> = 0..=1_000;

#[form(schema = rpg_adventure_event, fields = [title, description, emoji])]
pub struct AdventureEvent;

impl PageForm for AdventureEvent {
    const NAME: &'static str = "adventure_details";
    const FIELDS: &'static [Field] = &[
        (KEPT, Json),
        ("emoji", Words),
        ("title", Words),
        ("description", Words),
    ];
    const LISTS: &'static [List] = &[List {
        name: CHOICES,
        most: MOST_CHOICES,
        fields: &[
            ("text", Words),
            ("hpEffect", Number),
            ("coinEffect", Number),
            ("xpEffect", Number),
            ("minLevel", Number),
            ("titleId", Words),
        ],
        lists: &[],
    }];
}

impl RuniqueForm for AdventureEvent {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

/// An event within what a screen of Discord shows.
pub struct SentEvent {
    pub title: String,
    description: String,
    emoji: String,
    choices: Vec<Value>,
    /// The titles its choices give, each once.
    pub gives: HashSet<String>,
}

impl AdventureEvent {
    /// What `sent` says of an event. The route checks the titles it gives.
    pub fn read(sent: &Value) -> Result<SentEvent, Failure> {
        let title = text(sent.get("title"));
        if title.is_empty() || length(title) > LONGEST_EVENT_TITLE {
            let why = tf("api.adventure_title_length", &[LONGEST_EVENT_TITLE]);
            return Err(Failure::wrong_saying(&why));
        }
        let description = text(sent.get("description"));
        if description.is_empty() || length(description) > LONGEST_EVENT {
            let why = tf("api.adventure_description_length", &[LONGEST_EVENT]);
            return Err(Failure::wrong_saying(&why));
        }
        let emoji = match text(sent.get("emoji")) {
            "" => USUAL_EMOJI,
            emoji => cut_text(emoji, LONGEST_EMOJI),
        };
        let lines = sent.get(CHOICES).and_then(Value::as_array);
        let lines = lines
            .filter(|choices| !choices.is_empty())
            .ok_or_else(|| bad_request("api.adventure_choice_missing"))?;
        if lines.len() > MOST_CHOICES {
            let why = tf("api.adventure_too_many_choices", &[MOST_CHOICES]);
            return Err(Failure::wrong_saying(&why));
        }

        let mut choices = Vec::with_capacity(lines.len());
        let mut gives = HashSet::new();
        for (place, choice) in (1..).zip(lines) {
            let label = text(choice.get("text"));
            if label.is_empty() || length(label) > LONGEST_CHOICE {
                let why = tf("api.adventure_choice_text_length", &[place, LONGEST_CHOICE]);
                return Err(Failure::wrong_saying(&why));
            }
            let read = |field, limits, named| effect(choice, field, limits, place, named);
            let title_id = Some(text(choice.get("titleId"))).filter(|id| !id.is_empty());
            choices.push(json!({
                "text": label,
                "hpEffect": read("hpEffect", HEALTH, "api.adventure_choice_health")?,
                "coinEffect": read("coinEffect", COINS, "api.adventure_choice_coins")?,
                "xpEffect": read("xpEffect", XP, "api.adventure_choice_xp")?,
                "minLevel": read("minLevel", LEVEL, "api.adventure_choice_level")?,
                "titleId": title_id,
            }));
            gives.extend(title_id.map(str::to_string));
        }
        Ok(SentEvent {
            title: title.to_string(),
            description: description.to_string(),
            emoji: emoji.to_string(),
            choices,
            gives,
        })
    }
}

impl SentEvent {
    /// The columns to write, under `title`.
    pub fn into_columns(self, title: String) -> ActiveModel {
        ActiveModel {
            title: Set(title),
            description: Set(self.description),
            emoji: Set(self.emoji),
            choices: Set(Value::Array(self.choices)),
            ..Default::default()
        }
    }
}

/// An effect of a choice: none when it wasn't filled in.
fn effect(
    choice: &Value,
    field: &str,
    limits: RangeInclusive<i32>,
    place: usize,
    named: &str,
) -> Result<i32, Failure> {
    let Some(sent) = choice.get(field) else {
        return Ok(0);
    };
    let label = tf(named, &[place]);
    let Some(number) = number(Some(sent)) else {
        return Err(Failure::wrong_saying(&tf(
            "api.adventure_number_expected",
            &[&label],
        )));
    };
    let whole = number.trunc();
    let (least, most) = (*limits.start(), *limits.end());
    if whole < f64::from(least) || whole > f64::from(most) {
        let why = tf(
            "api.adventure_number_out_of_range",
            &[label, least.to_string(), most.to_string()],
        );
        return Err(Failure::wrong_saying(&why));
    }
    Ok(whole as i32)
}
