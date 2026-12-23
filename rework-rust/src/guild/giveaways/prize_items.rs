//! `GET /giveaways/items`: the items of the game a draw may give. The page
//! of the economy lists them too, behind its own right: who runs the draws
//! without touching the game still has to pick one.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::Condition;

use super::{Doing, enter};
use crate::{
    common::response::Failure,
    entities::rpg_item::{Column, Entity},
    guild::access::InGuild,
};

/// `GET /giveaways/items`, by name: those of the server and those the game
/// ships with.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;

    let items = Entity::find()
        .select_only()
        .columns([Column::Id, Column::Name, Column::Emoji])
        .filter(
            Condition::any()
                .add(Column::GuildId.is_null())
                .add(Column::GuildId.eq(data_id)),
        )
        .order_by_asc(Column::Name)
        .into_tuple::<(String, String, String)>()
        .all(db)
        .await?;
    let items: Vec<Value> = items
        .iter()
        .map(|(id, name, emoji)| json!({ "id": id, "name": name, "emoji": emoji }))
        .collect();
    Ok(Json(json!({ "items": items })).into_response())
}
