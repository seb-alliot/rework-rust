//! `POST /economy/events`, `PATCH` and `DELETE /economy/events/{event_id}`:
//! what a server changes in the journeys of the game.
//!
//! Nobody writes a shipped event: changing one, or taking it out of the draw,
//! writes a copy of the server's own under the same title.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::ActiveValue::Unchanged;

use super::{
    adventure_events::{
        LONGEST_CHOICE, LONGEST_DESCRIPTION, LONGEST_TITLE, MOST_CHOICES, choices, of_server,
        resolved, same_title,
    },
    enter, refused, written,
};
use crate::{
    common::{
        request::JsonBody,
        response::Failure,
        sent_values::{cut, length, number, text},
    },
    entities::{
        rpg_adventure_event::{ActiveModel, Entity, Model},
        rpg_title,
    },
    guild::{access::InGuild, network::data_server},
};

const LONGEST_EMOJI: usize = 64;
const USUAL_EMOJI: &str = "🌲";

const HEALTH: RangeInclusive<i32> = -1_000..=1_000;
const COINS: RangeInclusive<i32> = -100_000..=100_000;
const XP: RangeInclusive<i32> = 0..=100_000;
const LEVEL: RangeInclusive<i32> = 0..=1_000;

#[derive(Deserialize)]
pub struct EventInPath {
    event_id: String,
}

fn invalid(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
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
        return Err(invalid(&tf("api.adventure_number_expected", &[&label])));
    };
    let whole = number.trunc();
    let (least, most) = (*limits.start(), *limits.end());
    if whole < f64::from(least) || whole > f64::from(most) {
        let why = tf(
            "api.adventure_number_out_of_range",
            &[label, least.to_string(), most.to_string()],
        );
        return Err(invalid(&why));
    }
    Ok(whole as i32)
}

/// An event within what a screen of Discord shows.
struct Sent {
    title: String,
    description: String,
    emoji: String,
    choices: Vec<Value>,
    /// The titles its choices give, each once.
    gives: HashSet<String>,
}

impl Sent {
    fn read(body: &Value) -> Result<Self, Failure> {
        let title = text(body.get("title"));
        if title.is_empty() || length(title) > LONGEST_TITLE {
            return Err(invalid(&tf("api.adventure_title_length", &[LONGEST_TITLE])));
        }
        let description = text(body.get("description"));
        if description.is_empty() || length(description) > LONGEST_DESCRIPTION {
            let why = tf("api.adventure_description_length", &[LONGEST_DESCRIPTION]);
            return Err(invalid(&why));
        }
        let emoji = match text(body.get("emoji")) {
            "" => USUAL_EMOJI,
            emoji => cut(emoji, LONGEST_EMOJI),
        };
        let sent = body.get("choices").and_then(Value::as_array);
        let sent = sent
            .filter(|choices| !choices.is_empty())
            .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.adventure_choice_missing"))?;
        if sent.len() > MOST_CHOICES {
            let why = tf("api.adventure_too_many_choices", &[MOST_CHOICES]);
            return Err(invalid(&why));
        }

        let mut choices = Vec::with_capacity(sent.len());
        let mut gives = HashSet::new();
        for (place, choice) in (1..).zip(sent) {
            let label = text(choice.get("text"));
            if label.is_empty() || length(label) > LONGEST_CHOICE {
                let why = tf("api.adventure_choice_text_length", &[place, LONGEST_CHOICE]);
                return Err(invalid(&why));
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
        Ok(Self {
            title: title.to_string(),
            description: description.to_string(),
            emoji: emoji.to_string(),
            choices,
            gives,
        })
    }

    /// The columns to write, under `title`.
    fn into_columns(self, title: String) -> ActiveModel {
        ActiveModel {
            title: Set(title),
            description: Set(self.description),
            emoji: Set(self.emoji),
            choices: Set(Value::Array(self.choices)),
            ..Default::default()
        }
    }
}

/// Refuses a title of another server as a reward.
async fn check_titles(db: &ADb, data_id: &str, gives: &HashSet<String>) -> Result<(), Failure> {
    if gives.is_empty() {
        return Ok(());
    }
    let wanted: Vec<&str> = gives.iter().map(String::as_str).collect();
    let known = rpg_title::Entity::find()
        .filter(rpg_title::Column::GuildId.eq(data_id))
        .filter(rpg_title::Column::Id.is_in(wanted))
        .count(db)
        .await?;
    if known < gives.len() as u64 {
        return Err(refused(StatusCode::BAD_REQUEST, "api.game_title_elsewhere"));
    }
    Ok(())
}

fn unknown() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.adventure_not_found")
}

fn titled<'a>(events: &'a [Model], title: &str, is_shipped: bool) -> Option<&'a Model> {
    events
        .iter()
        .find(|event| event.guild_id.is_none() == is_shipped && same_title(&event.title, title))
}

/// Refuses the title of a shipped event, and one the server already uses.
fn check_free(events: &[Model], title: &str, except: Option<&str>) -> Result<(), Failure> {
    if titled(events, title, true).is_some() {
        return Err(refused(StatusCode::CONFLICT, "api.adventure_shipped_title"));
    }
    let is_taken = events.iter().any(|event| {
        event.guild_id.is_some()
            && Some(event.id.as_str()) != except
            && same_title(&event.title, title)
    });
    if is_taken {
        let why = tf("api.adventure_title_taken", &[title]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    Ok(())
}

/// `POST /economy/events`: adds an event, or writes the one whose `id` is sent.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.body_missing"));
    }
    let data_id = data_server(db, &member.guild_id).await;
    let sent = Sent::read(&body)?;
    check_titles(db, &data_id, &sent.gives).await?;

    let mut events = of_server(db, &data_id).await?;
    let id = text(body.get("id"));
    // The row to change, `None` to add one, and the title it takes.
    let (row_id, title) = if id.is_empty() {
        check_free(&events, &sent.title, None)?;
        (None, sent.title.clone())
    } else {
        let changed = events.iter().find(|event| event.id == id);
        let changed = changed.ok_or_else(unknown)?;
        if changed.guild_id.is_none() {
            // The title is what hides the original: a copy keeps it.
            let copy = titled(&events, &changed.title, false);
            (copy.map(|copy| copy.id.clone()), changed.title.clone())
        } else if let Some(original) = titled(&events, &changed.title, true) {
            (Some(changed.id.clone()), original.title.clone())
        } else {
            check_free(&events, &sent.title, Some(id))?;
            (Some(changed.id.clone()), sent.title.clone())
        }
    };

    let columns = sent.into_columns(title);
    let is_new = row_id.is_none();
    let saved = if let Some(row_id) = row_id {
        let row = ActiveModel {
            id: Unchanged(row_id),
            ..columns
        };
        row.update(db).await?
    } else {
        let row = ActiveModel {
            guild_id: Set(Some(data_id)),
            ..columns
        };
        row.insert(db).await?
    };
    events.retain(|event| event.id != saved.id);
    let (saved_id, title) = (saved.id.clone(), saved.title.clone());
    events.push(saved);

    let shown = resolved(&events);
    let event = shown
        .into_iter()
        .find(|event| event["id"] == saved_id.as_str())
        .ok_or_else(unknown)?;
    let action = if is_new {
        "Création événement de voyage"
    } else {
        "Modification événement de voyage"
    };
    let details = if event["overridesGlobal"] == true {
        format!("{title} - version propre au serveur de l’événement livré")
    } else {
        title
    };
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "event": event })).into_response())
}

/// `PATCH /economy/events/{event_id}`: `{ enabled }`, takes a shipped event
/// out of the draw or puts it back. A copy without a choice hides it.
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let Some(is_on) = body.get("enabled").and_then(Value::as_bool) else {
        return Err(refused(StatusCode::BAD_REQUEST, "api.game_switch_missing"));
    };
    let data_id = data_server(db, &member.guild_id).await;
    let events = of_server(db, &data_id).await?;
    let event = events.iter().find(|event| event.id == event_id);
    let event = event.ok_or_else(unknown)?;
    let original = titled(&events, &event.title, true)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.adventure_only_shipped_switch"))?;
    let copy = titled(&events, &original.title, false);
    let is_customized = copy.is_some_and(|copy| !choices(&copy.choices).is_empty());

    if is_on {
        if let Some(copy) = copy.filter(|_| !is_customized) {
            Entity::delete_by_id(copy.id.as_str()).exec(db).await?;
        }
    } else if is_customized {
        return Err(refused(StatusCode::CONFLICT, "api.adventure_customized"));
    } else if copy.is_none() {
        let hidden = ActiveModel {
            guild_id: Set(Some(data_id)),
            title: Set(original.title.clone()),
            description: Set(original.description.clone()),
            emoji: Set(original.emoji.clone()),
            choices: Set(json!([])),
            ..Default::default()
        };
        hidden.insert(db).await?;
    }

    let action = if is_on {
        "Réactivation événement de voyage"
    } else {
        "Désactivation événement de voyage"
    };
    written(&engine, &member, "Manuel", action, &original.title).await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// `DELETE /economy/events/{event_id}`: an event of the server. Removing a
/// copy brings the original back.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let events = of_server(db, &data_id).await?;
    let event = events.iter().find(|event| event.id == event_id);
    let event = event.ok_or_else(unknown)?;
    if event.guild_id.is_none() {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.adventure_shipped_kept",
        ));
    }
    let is_restored = titled(&events, &event.title, true).is_some();
    Entity::delete_by_id(event.id.as_str()).exec(db).await?;

    let action = if is_restored {
        "Restauration événement de voyage livré"
    } else {
        "Suppression événement de voyage"
    };
    written(&engine, &member, "Manuel", action, &event.title).await;
    Ok(Json(json!({ "success": true, "restoredGlobal": is_restored })).into_response())
}
