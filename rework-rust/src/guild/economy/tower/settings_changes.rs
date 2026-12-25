//! `POST /economy/tower` and `POST /economy/tower/layout`: the settings of the
//! Tower, and the floors drawn for it.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{floors, floors_of, settings_shown};
use crate::{enter, formulaires::TowerSettings, record_write, refused};
use base::common::{
    database::db::{create_or_change, now},
    web::{request::JsonBody, response::Failure},
};
use entities_games::rpg_tower_config::{ActiveModel, Column, Model};
use guild_core::access::InGuild;

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

fn answer(tower: &Model) -> Response {
    let settings = settings_shown(Some(tower), &floors_of(tower));
    Json(json!({ "settings": settings })).into_response()
}

/// `POST /economy/tower`.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let row = ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        ..TowerSettings::read(&body).map_err(|why| Failure::refused(WRONG, &why))?
    };
    let tower = create_or_change(db, row, &[Column::GuildId]).await?;

    let state = if tower.enabled { "ouverte" } else { "fermée" };
    let details = format!("{} ({state}, mode {})", tower.name, tower.entry_mode);
    record_write(&engine, &member, "Manuel", "Réglages de la Tour", &details).await;
    Ok(answer(&tower))
}

/// `POST /economy/tower/layout`: `{ floors }`, in the order of the climb, or
/// `{ layout }` for a single one. Without any the tower makes its own. A
/// player keeps the map of the floor they are on.
pub async fn draw(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let sent: Vec<Value> = match body.get("floors").and_then(Value::as_array) {
        Some(floors) => floors.clone(),
        None => {
            let single = body.get("layout").filter(|floor| !floor.is_null());
            single.cloned().into_iter().collect()
        }
    };
    let drawn = floors::drawn(&sent).map_err(|why| Failure::refused(WRONG, &why))?;
    let row = ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        layout_enabled: Set(true),
        layouts: Set(json!(floors::floors_as_json(&drawn))),
        // The only map of an older tower: the floors take its place.
        layout: Set(None),
        // The bot reads the floors again when this date moves.
        floors_updated_at: Set(now()),
        ..Default::default()
    };
    let tower = create_or_change(db, row, &[Column::GuildId]).await?;

    let details = floors::counted(&drawn);
    record_write(&engine, &member, "Manuel", "Étages de la Tour", &details).await;
    Ok(answer(&tower))
}
