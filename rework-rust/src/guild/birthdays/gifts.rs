//! The items a birthday may give.
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};

use crate::ListedGift;
use entities_games::rpg_item as item;

const MOST_ITEMS: u64 = 500;

/// The items a birthday may give: those of the server and those the game ships
/// with.
pub(crate) fn may_be_given(data_id: &str) -> Condition {
    Condition::any()
        .add(item::Column::GuildId.is_null())
        .add(item::Column::GuildId.eq(data_id))
}

/// The items a birthday may give, by name.
pub(crate) async fn offered(db: &ADb, data_id: &str) -> Result<Vec<ListedGift>, DbErr> {
    let items: Vec<(String, String, String)> = item::Entity::find()
        .select_only()
        .columns([item::Column::Id, item::Column::Name, item::Column::Emoji])
        .filter(may_be_given(data_id))
        .order_by_asc(item::Column::Name)
        .limit(MOST_ITEMS)
        .into_tuple()
        .all(db)
        .await?;
    Ok(items
        .into_iter()
        .map(|(id, name, emoji)| ListedGift { id, name, emoji })
        .collect())
}
