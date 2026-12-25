//! `POST /economy/tower/clan` and `POST /economy/tower/clan/layout`: the
//! settings of the tower of the clans, and the floors drawn for it.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{clan, floors};
use crate::{enter, formulaires::towers::clan_tower, record_write, refused};
use base::common::{
    database::db::{create_or_change, now},
    web::{request::JsonBody, response::Failure},
};
use entities_games::rpg_clan_tower_config::{ActiveModel, Column, Entity};
use guild_core::access::InGuild;

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

/// `POST /economy/tower/clan`: a setting that isn't sent stays as it is.
pub async fn save_clan_tower(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let before = Entity::find_by_id(member.guild_id.clone()).one(db).await?;
    let before = clan::Settings::of(before.as_ref()).shown;
    let Some(columns) = clan_tower::read(&body, &before) else {
        return Err(refused(WRONG, "api.tower_milestones_order"));
    };
    let row = ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        ..columns
    };
    let tower = create_or_change(db, row, &[Column::GuildId]).await?;

    let state = if tower.enabled {
        "activée"
    } else {
        "désactivée"
    };
    let details = format!(
        "{} ({state}, {} pts par étage)",
        tower.name, tower.points_per_floor
    );
    let action = "Réglages de la Tour de clan";
    record_write(&engine, &member, "Manuel", action, &details).await;
    let settings = clan::Settings::of(Some(&tower)).shown;
    Ok(Json(json!({ "settings": settings })).into_response())
}

/// `POST /economy/tower/clan/layout`: `{ floors }`, as those of the Tower.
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
    let sent = body.get("floors").and_then(Value::as_array);
    let sent = sent.map(Vec::as_slice).unwrap_or_default();
    let drawn = floors::drawn(sent).map_err(|why| Failure::refused(WRONG, &why))?;
    let row = ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        layouts: Set(json!(floors::floors_as_json(&drawn))),
        floors_updated_at: Set(now()),
        ..Default::default()
    };
    let tower = create_or_change(db, row, &[Column::GuildId]).await?;

    let action = "Étages de la Tour de clan";
    let details = floors::counted(&drawn);
    record_write(&engine, &member, "Manuel", action, &details).await;
    let settings = clan::Settings::of(Some(&tower)).shown;
    Ok(Json(json!({ "settings": settings })).into_response())
}
