//! Wearing an item, changing it for another copy, or taking it off. Only the slot and the
//! mark of the copy are written: what a character is worth is counted at each read.
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};

use base_database::db::now;
use entities_games::{
    rpg_item::{Entity as Items, Model as Item},
    rpg_item_instance::{Column as Forged, Entity as ForgedCopies},
    rpg_profile::{Column as Profile, Entity as Profiles},
};
use guild_progression::{
    players::{
        Character, Playing,
        bag::Bag,
        copies::Copies,
        slots::{Slot, Wears},
    },
    refusals::{Refusal, Stopped},
};

/// Which copy of an item is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which<'a> {
    /// The one worn, else the most forged one.
    Usual,
    Plain,
    Copy(&'a str),
}

/// What became of the item.
pub struct Toggled {
    pub item: Item,
    pub is_worn: bool,
}

/// Wears the copy, or takes it off when it is the one worn. Another copy of an item already
/// worn takes its place without freeing the slot.
pub async fn toggle(
    player: &impl Playing,
    item_id: &str,
    which: Which<'_>,
) -> Result<Toggled, Stopped> {
    let not_owned = || Stopped::from(Refusal::of("rpg_err_item_not_in_inventory", &[]));
    let known = player.player().await?;
    let item = Items::find_by_id(item_id).one(player.db()).await?;
    let item = item.ok_or_else(not_owned)?;

    let transaction = player.db().begin().await?;
    let wearer = known.hold(&transaction).await?;
    let held = wearer.held(&transaction, item_id).await?;
    if held.quantity == 0 {
        return Err(not_owned());
    }
    let Some(family) = Slot::for_item(&item.kind) else {
        return Err(Refusal::of("rpg_err_equip_type", &[]).into());
    };
    let copies = wearer.copies(&transaction, Some(&[item_id])).await?;
    let worn_in = wearer.slot_of(item_id);
    let marked = copies.iter().find(|copy| copy.equipped);
    // `None` stands for a plain copy.
    let asked = match which {
        Which::Usual if worn_in.is_some() => marked.map(|copy| copy.id.as_str()),
        Which::Usual => copies.first().map(|copy| copy.id.as_str()),
        Which::Plain => None,
        Which::Copy(copy_id) => Some(copy_id),
    };
    let is_there = asked.map_or(held.plain > 0, |asked| {
        copies.iter().any(|copy| copy.id == asked)
    });
    if !is_there {
        return Err(Refusal::of("rpg_err_copy_not_in_inventory", &[]).into());
    }

    let is_worn = if let Some(slot) = worn_in {
        let is_the_one_worn = asked == marked.map(|copy| copy.id.as_str());
        if is_the_one_worn {
            fill(&transaction, &wearer.id, slot, None).await?;
        }
        let kept = asked.filter(|_| !is_the_one_worn);
        mark(&transaction, &wearer.id, item_id, kept).await?;
        !is_the_one_worn
    } else {
        if item.level_required > 0 && wearer.level < item.level_required {
            let levels = [
                ("level", i64::from(item.level_required)),
                ("current", i64::from(wearer.level)),
            ];
            return Err(Refusal::counting("rpg_err_item_level", &levels).into());
        }
        let slot = if family == Slot::Accessory {
            // Which one to give up is for the player to say.
            wearer
                .free_accessory()
                .ok_or_else(|| all_taken(wearer.level, &item))?
        } else {
            family
        };
        if let Some(replaced) = wearer.worn_in(slot) {
            mark(&transaction, &wearer.id, replaced, None).await?;
        }
        fill(&transaction, &wearer.id, slot, Some(item_id)).await?;
        mark(&transaction, &wearer.id, item_id, asked).await?;
        true
    };
    transaction.commit().await?;
    Ok(Toggled { item, is_worn })
}

fn all_taken(level: i32, item: &Item) -> Refusal {
    let open = Slot::open_at(level).filter(|slot| slot.family() == Slot::Accessory);
    let open = open.count().to_string();
    let values = [("slots", open.as_str()), ("item", item.name.as_str())];
    Refusal::of("rpg_err_accessory_slots_full", &values)
}

async fn fill(
    transaction: &DatabaseTransaction,
    profile_id: &str,
    slot: Slot,
    item_id: Option<&str>,
) -> Result<(), DbErr> {
    Profiles::update_many()
        .col_expr(slot.column(), Expr::value(item_id))
        .col_expr(Profile::UpdatedAt, Expr::value(now()))
        .filter(Profile::Id.eq(profile_id))
        .exec(transaction)
        .await?;
    Ok(())
}

/// Marks this copy of the item as the one worn, and no other; none of them for a plain one.
async fn mark(
    transaction: &DatabaseTransaction,
    profile_id: &str,
    item_id: &str,
    worn: Option<&str>,
) -> Result<(), DbErr> {
    let is_worn = worn.map_or_else(|| Expr::value(false), |copy_id| Forged::Id.eq(copy_id));
    ForgedCopies::update_many()
        .col_expr(Forged::Equipped, is_worn)
        .col_expr(Forged::UpdatedAt, Expr::value(now()))
        .filter(Forged::RpgProfileId.eq(profile_id))
        .filter(Forged::ItemId.eq(item_id))
        .exec(transaction)
        .await?;
    Ok(())
}
