//! `GET /economy/events`: what a journey of the game may run into.
//!
//! The shipped events belong to no server. A server changing one writes its
//! own under the same title, which then hides the original; one written
//! without any choice takes the original out of the draw.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    enter,
    formulaires::{LONGEST_CHOICE, LONGEST_EVENT, LONGEST_EVENT_TITLE, MOST_CHOICES},
};
use base_web::response::Failure;
use base_writing::sent_values::number;
use entities_games::rpg_adventure_event::{Column, Entity, Model};
use guild_core::{access::InGuild, network::data_server};

/// A title as two events are compared by.
pub(crate) fn title_key(title: &str) -> String {
    title.trim().to_lowercase()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownChoice<'a> {
    pub text: &'a str,
    pub hp_effect: i64,
    pub coin_effect: i64,
    pub xp_effect: i64,
    pub min_level: i64,
    pub title_id: Option<&'a str>,
}

/// The choices of an event as stored. A damaged line simply has none, and an
/// effect that isn't a number is no effect.
pub(crate) fn choices(stored: &Value) -> Vec<ShownChoice<'_>> {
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
            Some(ShownChoice {
                text,
                hp_effect: whole(choice.get("hpEffect")),
                coin_effect: whole(choice.get("coinEffect")),
                xp_effect: whole(choice.get("xpEffect")),
                min_level: whole(choice.get("minLevel")),
                title_id: title,
            })
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvent<'a> {
    pub id: &'a str,
    pub guild_id: Option<&'a str>,
    pub title: &'a str,
    pub description: &'a str,
    pub emoji: &'a str,
    pub enabled: bool,
    pub choices: Vec<ShownChoice<'a>>,
    pub scope: &'static str,
    pub overrides_global: bool,
}

/// `has_original`: a shipped event has the same title.
pub(crate) fn shown(event: &Model, has_original: bool) -> ShownEvent<'_> {
    let choices = choices(&event.choices);
    let is_own = event.guild_id.is_some();
    ShownEvent {
        id: &event.id,
        guild_id: event.guild_id.as_deref(),
        title: &event.title,
        description: &event.description,
        emoji: &event.emoji,
        enabled: !choices.is_empty(),
        choices,
        scope: if is_own { "GUILD" } else { "GLOBAL" },
        overrides_global: is_own && has_original,
    }
}

/// The events of a server: its own, and the shipped ones it didn't rewrite.
fn resolved(events: &[Model]) -> Vec<ShownEvent<'_>> {
    let titles: Vec<String> = events.iter().map(|event| title_key(&event.title)).collect();
    let titles_of = |is_shipped: bool| -> HashSet<&str> {
        let events = events.iter().zip(&titles);
        events
            .filter(|(event, _)| event.guild_id.is_none() == is_shipped)
            .map(|(_, title)| title.as_str())
            .collect()
    };
    let (shipped, own) = (titles_of(true), titles_of(false));
    events
        .iter()
        .zip(&titles)
        .filter(|(event, title)| event.guild_id.is_some() || !own.contains(title.as_str()))
        .map(|(event, title)| shown(event, shipped.contains(title.as_str())))
        .collect()
}

/// The events a server knows, its own and the shipped ones, by title.
pub(crate) async fn of_server(db: &ADb, data_id: &str) -> Result<Vec<Model>, DbErr> {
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

#[derive(Serialize)]
pub struct EventsAnswer<'a> {
    pub events: Vec<ShownEvent<'a>>,
    pub limits: EventsLimits,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventsLimits {
    pub title_max: usize,
    pub description_max: usize,
    pub choices_max: usize,
    pub choice_text_max: usize,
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
    Ok(Json(EventsAnswer {
        events: resolved(&events),
        limits: EventsLimits {
            title_max: LONGEST_EVENT_TITLE,
            description_max: LONGEST_EVENT,
            choices_max: MOST_CHOICES,
            choice_text_max: LONGEST_CHOICE,
        },
    })
    .into_response())
}
