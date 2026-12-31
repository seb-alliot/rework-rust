//! The altar: scrolls put on the gear worn, and enchantments taken off it. A scroll that
//! fails is lost with its coins (`rpgEnchantService.ts`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::DatabaseTransaction,
};

use super::{
    enchantments::{self, Enchantment, capacity},
    worn::{WornPiece, WornPieces},
};
use crate::bag_uses::contents;
use entities_games::{
    rpg_item::{Entity as Items, Model as Item},
    rpg_profile::Model as Player,
};
use guild_progression::{
    objectives::Objectives,
    players::{
        Playing,
        bag::Bag,
        copies::{Copies, Progression},
        slots::Slot,
    },
    purses::purchases::Purchase,
    quests::Objective,
    refusals::{Refusal, Stopped},
};
use guild_rpg::{chance::SeededRng, characters::enchantments::MOST_TIER};

const SCROLL: &str = "SCROLL";
const LEAST_CHANCE: f64 = 0.35;

/// A scroll of the bag, and what it puts on a piece.
pub struct Scroll {
    pub item: Item,
    pub quantity: i32,
    pub enchantment: &'static Enchantment,
    pub tier: i32,
}

impl Scroll {
    /// `None` when the game no longer knows its enchantment.
    fn of(item: Item, quantity: i32) -> Option<Self> {
        let enchantment = item.enchant_id.as_deref().and_then(enchantments::known)?;
        let tier = Ord::clamp(item.enchant_tier, 1, MOST_TIER);
        Some(Self {
            item,
            quantity,
            enchantment,
            tier,
        })
    }

    pub const fn price(&self) -> i32 {
        self.enchantment.price * self.tier
    }

    /// From 0 to 1; the first tier never fails.
    pub fn chance(&self) -> f64 {
        (1.0 - f64::from(self.tier - 1) * 0.2).max(LEAST_CHANCE)
    }

    pub fn fits(&self, piece: &WornPiece) -> bool {
        self.enchantment.slots.contains(&piece.slot.family())
    }
}

/// The gear a player wears, and the scrolls they have.
pub struct Altar {
    pub pieces: Vec<WornPiece>,
    pub scrolls: Vec<Scroll>,
}

pub async fn altar(player: &impl Playing, known: &Player) -> Result<Altar, DbErr> {
    let db = player.db();
    let bag = contents(db, known).await?.into_iter();
    let scrolls = bag.filter(|(item, _)| item.kind == SCROLL);
    Ok(Altar {
        scrolls: scrolls
            .filter_map(|(item, quantity)| Scroll::of(item, quantity))
            .collect(),
        pieces: known.pieces(db).await?,
    })
}

/// The tier of an enchantment among those of a piece.
fn tier_of(placed: &[Value], id: &str) -> Option<i64> {
    let placed = placed.iter().find(|one| one["id"] == id);
    placed.and_then(|one| one["tier"].as_i64())
}

struct Engraving<'a> {
    piece: &'a WornPiece,
    scroll: &'a Scroll,
}

impl Purchase for Engraving<'_> {
    /// Whether the scroll took.
    type Delivered = bool;

    fn price(&self, _: &Player) -> i32 {
        self.scroll.price()
    }

    fn too_poor(&self, balance: i32, price: i32) -> Refusal {
        let values = [("cost", i64::from(price)), ("balance", i64::from(balance))];
        Refusal::counting("rpg_err_enchant_cost", &values)
    }

    /// An enchantment is only made stronger, never put twice, and a piece takes as many as
    /// its rarity allows.
    async fn check(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        let Some(worn) = self.piece.as_it_is(transaction, player).await? else {
            return Err(Refusal::of("rpg_err_enchant_failed", &[]).into());
        };
        let (item, enchantment) = (&self.piece.item, self.scroll.enchantment);
        match tier_of(&worn.enchantments, enchantment.id) {
            Some(tier) if tier >= i64::from(self.scroll.tier) => {
                let values = [("item", item.name.as_str()), ("enchant", enchantment.name)];
                Err(Refusal::of("rpg_err_enchant_already", &values).into())
            }
            None if worn.enchantments.len() >= capacity(&item.rarity) => {
                let capacity = capacity(&item.rarity).to_string();
                let values = [
                    ("item", item.name.as_str()),
                    ("capacity", capacity.as_str()),
                ];
                Err(Refusal::of("rpg_err_enchant_no_slot", &values).into())
            }
            _ => Ok(()),
        }
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<bool, Stopped> {
        let scroll = self.scroll;
        if !player.lessen(transaction, &scroll.item.id, 1).await? {
            return Err(Refusal::of("rpg_err_enchant_failed", &[]).into());
        }
        if !SeededRng::unguessable().happens(scroll.chance()) {
            return Ok(false);
        }
        let (id, tier) = (scroll.enchantment.id, scroll.tier);
        let engraved = |mut worn: Progression| {
            let mut placed = worn.enchantments.iter_mut();
            match placed.find(|one| one["id"] == id) {
                Some(one) => one["tier"] = json!(tier),
                None => worn.enchantments.push(json!({ "id": id, "tier": tier })),
            }
            Some(worn)
        };
        let item_id = &self.piece.item.id;
        Ok(player.rework_worn(transaction, item_id, engraved).await?)
    }
}

/// What became of a scroll.
pub struct Engraved {
    pub piece: WornPiece,
    pub scroll: Scroll,
    pub price: i32,
    pub has_taken: bool,
}

/// Puts a scroll on what is worn in `slot`.
pub async fn engrave(
    player: &impl Playing,
    slot: Slot,
    scroll_id: &str,
) -> Result<Engraved, Stopped> {
    let refused = |why| Stopped::from(Refusal::of(why, &[]));
    let db = player.db();
    let known = player.player().await?;
    let piece = known.piece_in(db, slot).await?;
    let quantity = known.held(db, scroll_id).await?.quantity;
    let item = Items::find_by_id(scroll_id).one(db).await?;
    let Some(item) = item.filter(|_| quantity > 0) else {
        return Err(refused("rpg_err_scroll_not_owned"));
    };
    if item.kind != SCROLL || item.enchant_id.as_deref().is_none_or(str::is_empty) {
        return Err(refused("rpg_err_scroll_invalid"));
    }
    let Some(scroll) = Scroll::of(item, quantity) else {
        return Err(refused("rpg_err_enchant_gone"));
    };
    if !scroll.fits(&piece) {
        let values = [
            ("enchant", scroll.enchantment.name),
            ("item", piece.item.name.as_str()),
        ];
        return Err(Refusal::of("rpg_err_enchant_wrong_slot", &values).into());
    }
    let engraving = Engraving {
        piece: &piece,
        scroll: &scroll,
    };
    let bought = engraving.buy(player).await?;
    let spent = i64::from(bought.price);
    player.count(Objective::CoinsSpent, spent).await;
    Ok(Engraved {
        piece,
        scroll,
        price: bought.price,
        has_taken: bought.delivered,
    })
}

struct Erasing<'a> {
    piece: &'a WornPiece,
    enchantment: &'static Enchantment,
    price: i32,
}

impl Purchase for Erasing<'_> {
    type Delivered = ();

    fn price(&self, _: &Player) -> i32 {
        self.price
    }

    fn too_poor(&self, balance: i32, price: i32) -> Refusal {
        let values = [("cost", i64::from(price)), ("balance", i64::from(balance))];
        Refusal::counting("rpg_err_disenchant_cost", &values)
    }

    /// Asked before the payment: pressed twice, the second would pay for nothing.
    async fn check(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        let Some(worn) = self.piece.as_it_is(transaction, player).await? else {
            return Err(Refusal::of("rpg_err_disenchant_failed", &[]).into());
        };
        if tier_of(&worn.enchantments, self.enchantment.id).is_none() {
            let values = [
                ("item", self.piece.item.name.as_str()),
                ("enchant", self.enchantment.name),
            ];
            return Err(Refusal::of("rpg_err_enchant_not_on", &values).into());
        }
        Ok(())
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        let id = self.enchantment.id;
        let erased = |mut worn: Progression| {
            worn.enchantments.retain(|one| one["id"] != id);
            Some(worn)
        };
        let item_id = &self.piece.item.id;
        player.rework_worn(transaction, item_id, erased).await?;
        Ok(())
    }
}

/// Takes an enchantment off what is worn in `slot`; its scroll isn't given back. Gives the
/// piece, the enchantment and the price.
pub async fn erase(
    player: &impl Playing,
    slot: Slot,
    enchantment_id: &str,
) -> Result<(WornPiece, &'static Enchantment, i32), Stopped> {
    let known = player.player().await?;
    let piece = known.piece_in(player.db(), slot).await?;
    let Some(enchantment) = enchantments::known(enchantment_id) else {
        return Err(Refusal::of("rpg_err_enchant_gone", &[]).into());
    };
    let erasing = Erasing {
        piece: &piece,
        enchantment,
        price: player.rule("disenchantCost"),
    };
    let price = erasing.buy(player).await?.price;
    player.count(Objective::CoinsSpent, i64::from(price)).await;
    Ok((piece, enchantment, price))
}
