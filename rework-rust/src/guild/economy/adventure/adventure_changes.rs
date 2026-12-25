//! `POST /economy/events`, `PATCH` and `DELETE /economy/events/{event_id}`:
//! what a server changes in the journeys of the game.
//!
//! Nobody writes a shipped event: changing one, or taking it out of the draw,
//! writes a copy of the server's own under the same title.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::ActiveValue::Unchanged;

use super::adventure_events::{choices, of_server, resolved, same_title};
use crate::{enter, formulaires::AdventureEvent, record_write, refused};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_games::{
    rpg_adventure_event::{ActiveModel, Entity, Model},
    rpg_title,
};
use guild_core::{access::InGuild, network::data_server};

#[derive(Deserialize)]
pub struct EventInPath {
    event_id: String,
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
pub async fn save_adventure_event(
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
    let sent = AdventureEvent::read(&body)?;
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
    record_write(&engine, &member, "Manuel", action, &details).await;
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
    record_write(&engine, &member, "Manuel", action, &original.title).await;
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
    record_write(&engine, &member, "Manuel", action, &event.title).await;
    Ok(Json(json!({ "success": true, "restoredGlobal": is_restored })).into_response())
}
