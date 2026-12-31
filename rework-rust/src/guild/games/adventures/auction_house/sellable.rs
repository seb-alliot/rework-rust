//! What a player may sell: the plain copies they don't wear, and each forged one they don't
//! wear either.
use std::cmp::Reverse;

use runique::prelude::*;

use crate::bag_uses::contents;
use base_writing::format::name_sort_key;
use entities_games::{
    rpg_item::Model as Item,
    rpg_profile::{Entity as Players, Model as Player},
};
use guild_progression::players::{
    Playing,
    copies::{Copies, Progression},
    slots::Wears,
};

pub struct Sellable {
    pub item: Item,
    /// The forged copy; `None` for the plain ones.
    pub copy_id: Option<String>,
    pub progression: Progression,
    /// How many of them.
    pub count: i32,
}

/// The most precious first. Nothing for who never played.
pub async fn sellable_pieces(player: &impl Playing) -> Result<Vec<Sellable>, DbErr> {
    let db = player.db();
    let known: Option<Player> = search!(Players =>
        GuildId eq player.data_id(), UserId eq player.user_id())
    .first(db)
    .await?;
    let Some(known) = known else {
        return Ok(Vec::new());
    };
    let bag = contents(db, &known).await?;
    let copies = known.copies(db, None).await?;
    let mut pieces = Vec::new();
    for (item, quantity) in bag {
        let is_worn = known.slot_of(&item.id).is_some();
        let forged = || copies.iter().filter(|copy| copy.item_id == item.id);
        let is_worn_plain = is_worn && !forged().any(|copy| copy.equipped);
        let forged_count = i32::try_from(forged().count()).unwrap_or(i32::MAX);
        let plain = quantity
            .saturating_sub(forged_count)
            .saturating_sub(i32::from(is_worn_plain));
        if plain > 0 {
            pieces.push(Sellable {
                item: item.clone(),
                copy_id: None,
                progression: Progression::default(),
                count: plain,
            });
        }
        let free = forged().filter(|copy| !(is_worn && copy.equipped));
        pieces.extend(free.map(|copy| Sellable {
            item: item.clone(),
            copy_id: Some(copy.id.clone()),
            progression: Progression::of(copy),
            count: 1,
        }));
    }
    pieces.sort_by_cached_key(|piece| {
        let worth = i64::from(piece.item.price) * i64::from(1 + piece.progression.upgrade);
        (Reverse(worth), name_sort_key(&piece.item.name))
    });
    Ok(pieces)
}
