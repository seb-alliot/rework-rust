//! The items offered while `/give-item`, `/remove-item` and `/spawn-item` are typed.
use runique::prelude::*;

use super::typed::Typed;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    sending::calls::{CommandCall, Suggestion},
};
use entities_games::{
    rpg_inventory_item as owned,
    rpg_item::{Column, Entity},
    rpg_profile as player,
};
use guild_economy::rewards::reward_checks::items_of;
use guild_progression::coins;

/// Discord refuses the whole list for one more, or for one longer.
const MOST: u64 = 25;
const LONGEST: usize = 100;

/// Where the items come from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The bag of who types.
    OwnBag,
    /// The bag of the member named, else all the items.
    MemberBag,
    /// All the items of the server.
    Server,
}

pub async fn complete(call: &CommandCall, source: Source) -> Result<(), Failed> {
    let found = matching(call, source).await.unwrap_or_else(|error| {
        tracing::warn!(%error, "objets à proposer illisibles");
        Vec::new()
    });
    call.suggest(&found).await
}

async fn matching(call: &CommandCall, source: Source) -> Result<Vec<Suggestion>, DbErr> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(Vec::new());
    };
    let db = &call.engine.db;
    let data_id = coins::server_of(db, guild_id).await;
    let owner = match source {
        Source::OwnBag => Some(call.user_id.clone()),
        Source::MemberBag => call.member_so_far(),
        Source::Server => None,
    };
    let in_bag = match owner {
        Some(user_id) => bag_of(db, &data_id, &user_id).await?,
        None => Vec::new(),
    };
    let typed = call.typed().map_or("", |(_, typed)| typed);
    let items = search!(Entity => Name icontains typed, asc Id).into_select();
    let items = if in_bag.is_empty() && source != Source::OwnBag {
        items.filter(items_of(&data_id))
    } else {
        items.filter(Column::Id.is_in(in_bag))
    };
    let items = items.limit(MOST).all(db).await?;
    let choices = items.into_iter().map(|item| {
        let name = format!("{} {} ({})", item.emoji, item.name, item.kind);
        Suggestion {
            name: cut_text(&name, LONGEST).to_string(),
            value: item.id,
        }
    });
    Ok(choices.collect())
}

/// The items a member has at least one of.
async fn bag_of(db: &ADb, data_id: &str, user_id: &str) -> Result<Vec<String>, DbErr> {
    owned::Entity::find()
        .select_only()
        .column(owned::Column::ItemId)
        .inner_join(player::Entity)
        .filter(player::Column::GuildId.eq(data_id))
        .filter(player::Column::UserId.eq(user_id))
        .filter(owned::Column::Quantity.gt(0))
        .into_tuple()
        .all(db)
        .await
}
