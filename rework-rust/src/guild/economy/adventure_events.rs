//! `GET /economy/events`: what a journey of the game may run into.
//!
//! The shipped events belong to no server. A server changing one writes its
//! own under the same title, which then hides the original; one written
//! without any choice takes the original out of the draw.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::enter;
use crate::{
    common::{response::Failure, sent_values::number},
    entities::rpg_adventure_event::{Column, Entity, Model},
    guild::{access::InGuild, network::data_server},
};

/// What the form of an event accepts. Discord takes five buttons a row and
/// eighty characters a label.
pub(super) const LONGEST_TITLE: usize = 100;
pub(super) const LONGEST_DESCRIPTION: usize = 1000;
pub(super) const MOST_CHOICES: usize = 5;
pub(super) const LONGEST_CHOICE: usize = 80;

pub(super) fn same_title(one: &str, other: &str) -> bool {
    one.trim().to_lowercase() == other.trim().to_lowercase()
}

/// The choices of an event as stored. A damaged line simply has none, and an
/// effect that isn't a number is no effect.
pub(super) fn choices(stored: &Value) -> Vec<Value> {
    let Some(list) = stored.as_array() else {
        return Vec::new();
    };
    let whole = |value: Option<&Value>| number(value).map_or(0, |number| number.trunc() as i64);
    list.iter()
        .filter_map(|choice| {
            let text = choice.get("text")?.as_str()?;
            if text.trim().is_empty() {
                return None;
            }
            let title = choice
                .get("titleId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|title| !title.is_empty());
            Some(json!({
                "text": text,
                "hpEffect": whole(choice.get("hpEffect")),
                "coinEffect": whole(choice.get("coinEffect")),
                "xpEffect": whole(choice.get("xpEffect")),
                "minLevel": whole(choice.get("minLevel")),
                "titleId": title,
            }))
        })
        .collect()
}

/// The events of a server: its own, and the shipped ones it didn't rewrite.
pub(super) fn resolved(events: &[Model]) -> Vec<Value> {
    let (shipped, own): (Vec<&Model>, Vec<&Model>) =
        events.iter().partition(|event| event.guild_id.is_none());
    let has_twin = |event: &Model, among: &[&Model]| {
        among
            .iter()
            .any(|other| same_title(&other.title, &event.title))
    };
    events
        .iter()
        .filter(|event| event.guild_id.is_some() || !has_twin(event, &own))
        .map(|event| {
            let choices = choices(&event.choices);
            let is_own = event.guild_id.is_some();
            json!({
                "id": event.id,
                "guildId": event.guild_id,
                "title": event.title,
                "description": event.description,
                "emoji": event.emoji,
                "enabled": !choices.is_empty(),
                "choices": choices,
                "scope": if is_own { "GUILD" } else { "GLOBAL" },
                "overridesGlobal": is_own && has_twin(event, &shipped),
            })
        })
        .collect()
}

/// The events a server knows, its own and the shipped ones, by title.
pub(super) async fn of_server(db: &ADb, data_id: &str) -> Result<Vec<Model>, DbErr> {
    Entity::find()
        .filter(
            Condition::any()
                .add(Column::GuildId.is_null())
                .add(Column::GuildId.eq(data_id)),
        )
        .order_by_asc(Column::Title)
        .all(db)
        .await
}

/// `GET /economy/events`, by title, those taken out of the draw included.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let events = of_server(db, &data_id).await?;
    Ok(Json(json!({
        "events": resolved(&events),
        "limits": {
            "titleMax": LONGEST_TITLE,
            "descriptionMax": LONGEST_DESCRIPTION,
            "choicesMax": MOST_CHOICES,
            "choiceTextMax": LONGEST_CHOICE,
        },
    }))
    .into_response())
}
