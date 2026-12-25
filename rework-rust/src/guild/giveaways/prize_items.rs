//! `GET /giveaways/items`: the items of the game a draw may give. The page
//! of the economy lists them too, behind its own right: who runs the draws
//! without touching the game still has to pick one.
use runique::prelude::Serialize;
use runique::prelude::*;
use sea_orm::Condition;

use super::{Doing, enter};
use base::common::web::response::Failure;
use entities_games::rpg_item::{Column, Entity};
use guild_core::access::InGuild;

#[derive(Serialize)]
pub struct ItemsAnswer<'a> {
    pub items: Vec<ListedItem<'a>>,
}

#[derive(Serialize)]
pub struct ListedItem<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub emoji: &'a str,
}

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
    let items: Vec<_> = items
        .iter()
        .map(|(id, name, emoji)| ListedItem { id, name, emoji })
        .collect();
    Ok(Json(ItemsAnswer { items }).into_response())
}
