//! An item beside what the player wears, on its sheet in the bag and in the shop. Forge
//! counts; the enchantments are only named, a part of them being shares of the whole.
use runique::prelude::{serde_json::Value, *};

use super::item_texts::enchantment_names;
use discord_game_screens::{GameIcons, GameText, Seat};
use entities_games::{
    rpg_item::{Column, Entity, Model as Item},
    rpg_profile::Model as Player,
};
use guild_progression::players::{
    Playing,
    copies::{Copies, Progression},
    slots::{Slot, Wears},
};
use guild_rpg::characters::statistics::forged;

/// The most the field of an embed holds.
const LONGEST: usize = 1024;

/// A piece worn, and how it was worked on.
struct Worn {
    item: Item,
    progression: Progression,
}

pub trait Compares {
    /// The field that compares it: `None` for what isn't worn, or already is.
    ///
    /// A weapon or an armor is beside the one it replaces. An accessory takes a free slot
    /// when there is one, else it is beside each of those worn, the player choosing.
    fn comparison(
        &self,
        player: &Player,
        item: &Item,
        progression: &Progression,
    ) -> impl Future<Output = Result<Option<(String, String, bool)>, DbErr>> + Send;
}

impl Compares for Seat<'_> {
    async fn comparison(
        &self,
        player: &Player,
        item: &Item,
        progression: &Progression,
    ) -> Result<Option<(String, String, bool)>, DbErr> {
        let Some(family) = Slot::for_item(&item.kind) else {
            return Ok(None);
        };
        if player.slot_of(&item.id).is_some() {
            return Ok(None);
        }
        let mut worn = worn_by(self, player, family).await?;
        // Nothing to give up while a slot is free.
        if worn.iter().any(Option::is_none) {
            worn = vec![None];
        }
        let lines: Vec<String> = worn
            .iter()
            .map(|worn| beside(self, item, progression, worn.as_ref()))
            .collect();
        let name = self.said("rpg_item_field_compare");
        Ok(Some((name, lines.join("\n").shortened(LONGEST), false)))
    }
}

/// What the open slots of this family hold.
async fn worn_by(
    seat: &Seat<'_>,
    player: &Player,
    family: Slot,
) -> Result<Vec<Option<Worn>>, DbErr> {
    let slots = Slot::open_at(player.level).filter(|slot| slot.family() == family);
    let ids: Vec<Option<&str>> = slots.map(|slot| player.worn_in(slot)).collect();
    let known: Vec<&str> = ids.iter().copied().flatten().collect();
    if known.is_empty() {
        return Ok(vec![None]);
    }
    let copies = player.copies(seat.db(), Some(&known)).await?;
    let items = Entity::find()
        .filter(Column::Id.is_in(known))
        .all(seat.db())
        .await?;
    let worn = ids.into_iter().map(|id| {
        let item = items.iter().find(|item| Some(item.id.as_str()) == id)?;
        let copy = copies
            .iter()
            .find(|copy| copy.equipped && copy.item_id == item.id);
        Some(Worn {
            item: item.clone(),
            progression: copy.map(Progression::of).unwrap_or_default(),
        })
    });
    Ok(worn.collect())
}

/// One line: what is worn, what the numbers become, what the enchantments become.
fn beside(seat: &Seat<'_>, item: &Item, progression: &Progression, worn: Option<&Worn>) -> String {
    type Bonus = fn(&Item) -> i32;

    let blank = Progression::default();
    let of_worn = worn.map_or(&blank, |worn| &worn.progression);
    let label = worn.map_or_else(
        || seat.said("rpg_item_compare_free"),
        |worn| format!("{} {}", worn.item.emoji, worn.item.name),
    );
    let read: [(&str, Bonus); 4] = [
        ("rpgAtk", |item| item.atk_bonus),
        ("rpgDef", |item| item.def_bonus),
        ("rpgSpd", |item| item.spd_bonus),
        ("rpgHp", |item| item.hp_bonus),
    ];
    let numbers: Vec<String> = read
        .into_iter()
        .filter_map(|(icon, bonus)| {
            let value = forged(bonus(item), progression.upgrade);
            let before = worn.map_or(0.0, |worn| forged(bonus(&worn.item), of_worn.upgrade));
            let change = value - before;
            let change = if change > 0.0 {
                format!("+{change}")
            } else if change < 0.0 {
                format!("−{}", -change)
            } else if value == 0.0 {
                return None;
            } else {
                "=".to_string()
            };
            Some(format!("{} {value} ({change})", seat.emojis.icon(icon)))
        })
        .collect();
    let numbers = if numbers.is_empty() {
        seat.said("rpg_item_compare_no_stats")
    } else {
        numbers.join("  ")
    };

    let (new, old) = (&progression.enchantments, &of_worn.enchantments);
    let changes = [
        ("rpg_item_compare_enchants_gained", missing_from(old, new)),
        ("rpg_item_compare_enchants_lost", missing_from(new, old)),
    ];
    let mut line = format!("{label} : {numbers}");
    for (text, names) in changes {
        if !names.is_empty() {
            line.push_str(" · ");
            line.push_str(&seat.said_with(text, &[("enchants", &names)]));
        }
    }
    line
}

/// The names of the enchantments of `all` that `others` doesn't have at the same tier.
fn missing_from(others: &[Value], all: &[Value]) -> String {
    let missing: Vec<Value> = all
        .iter()
        .filter(|one| !others.contains(one))
        .cloned()
        .collect();
    enchantment_names(&missing, ", ")
}
