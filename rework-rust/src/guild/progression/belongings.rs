//! The items a member owns in the game, whatever gives them.
use runique::sea_orm::{Condition, TransactionTrait};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Alias, ExprTrait, Func, OnConflict};

use base_database::db::now;
use entities_games::{rpg_inventory_item as owned, rpg_item as item, rpg_profile as player};

/// The lines one statement writes: a statement only takes so many values.
const LINES_AT_ONCE: usize = 1000;

/// Those of `item_ids` the server may give: its own, and those the game ships with.
pub async fn known_items<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    item_ids: &[&str],
) -> Result<HashSet<String>, DbErr> {
    let known: Vec<String> = item::Entity::find()
        .select_only()
        .column(item::Column::Id)
        .filter(item::Column::Id.is_in(item_ids.iter().copied()))
        .filter(
            Condition::any()
                .add(item::Column::GuildId.is_null())
                .add(item::Column::GuildId.eq(data_id)),
        )
        .into_tuple()
        .all(db)
        .await?;
    Ok(known.into_iter().collect())
}

/// Gives an item to the member, whose character is created when they have none.
/// `false` for an item neither of the server nor of those the game ships with:
/// it was named by hand.
pub async fn give_item(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    item_id: &str,
    quantity: i32,
) -> Result<bool, DbErr> {
    if known_items(db, data_id, &[item_id]).await?.is_empty() {
        return Ok(false);
    }
    let transaction = db.begin().await?;
    add_item(&transaction, data_id, user_id, item_id, quantity).await?;
    transaction.commit().await?;
    Ok(true)
}

/// [`give_item`] for an item known to exist, in the transaction of what gives it.
pub async fn add_item<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    user_id: &str,
    item_id: &str,
    quantity: i32,
) -> Result<(), DbErr> {
    let given = HashMap::from([((user_id, item_id), quantity)]);
    add_items(db, data_id, &given).await
}

/// [`add_item`] for several members: how many of each item each of them gets.
pub async fn add_items<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    given: &HashMap<(&str, &str), i32>,
) -> Result<(), DbErr> {
    let mut given: Vec<(&str, &str, i32)> = given
        .iter()
        .map(|((user_id, item_id), quantity)| (*user_id, *item_id, *quantity))
        .collect();
    // Always in the same order: two such writes would otherwise wait for each other.
    given.sort_unstable();
    for batch in given.chunks(LINES_AT_ONCE) {
        let characters = characters_of(db, data_id, batch).await?;
        let mut lines = Vec::with_capacity(batch.len());
        for (user_id, item_id, quantity) in batch {
            let character = characters
                .get(*user_id)
                .ok_or_else(|| DbErr::RecordNotFound(format!("character of {user_id}")))?;
            lines.push(owned::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                rpg_profile_id: Set(character.clone()),
                item_id: Set((*item_id).to_string()),
                quantity: Set(*quantity),
            });
        }
        // An old line below zero starts again from zero: what is given would only
        // fill the hole.
        let held = Func::greatest([
            Expr::col((owned::Entity, owned::Column::Quantity)),
            Expr::val(0),
        ]);
        let added = Expr::col((Alias::new("excluded"), owned::Column::Quantity));
        owned::Entity::insert_many(lines)
            .on_conflict(
                OnConflict::columns([owned::Column::RpgProfileId, owned::Column::ItemId])
                    .value(owned::Column::Quantity, Expr::expr(held).add(added))
                    .to_owned(),
            )
            .exec_without_returning(db)
            .await?;
    }
    Ok(())
}

/// The character of each member of `batch`, sorted by member; created when they have none.
async fn characters_of<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    batch: &[(&str, &str, i32)],
) -> Result<HashMap<String, String>, DbErr> {
    let mut user_ids: Vec<&str> = batch.iter().map(|(user_id, ..)| *user_id).collect();
    user_ids.dedup();
    let rows = user_ids.into_iter().map(|user_id| player::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        last_energy_tick: Set(Some(now())),
        updated_at: Set(now()),
        ..Default::default()
    });
    let characters = player::Entity::insert_many(rows)
        .on_conflict(
            OnConflict::columns([player::Column::GuildId, player::Column::UserId])
                .update_column(player::Column::UpdatedAt)
                .to_owned(),
        )
        .exec_with_returning(db)
        .await?;
    Ok(characters
        .into_iter()
        .map(|character| (character.user_id, character.id))
        .collect())
}
