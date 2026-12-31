//! What a character wears, as forged and enchanted as it is (`equippedLabel`,
//! `accessoryLines` and `cardSlots` of `rpgPanelService.ts`).
use runique::prelude::*;

use crate::bag_screens::{
    item_texts::{enchantment_names, named},
    worn::{SlotTexts, locked_until},
};
use discord_game_screens::{GameIcons, Seat};
use entities_games::{
    rpg_item::{Entity as Items, Model as Item},
    rpg_item_instance::Model as ForgedCopy,
    rpg_profile::Model as Player,
};
use guild_progression::players::{
    copies::{Copies, Progression},
    slots::{SLOTS, Slot, Wears},
};
use guild_rpg_pictures::character_card::{CardItem, CardSlot};

pub(super) struct Gear {
    items: Vec<Item>,
    copies: Vec<ForgedCopy>,
}

impl Gear {
    pub(super) async fn of(db: &ADb, player: &Player) -> Result<Self, DbErr> {
        let worn = player.worn_items();
        let copies = player.copies(db, Some(&worn)).await?;
        let items = search!(Items => Id in (worn)).all(db).await?;
        Ok(Self { items, copies })
    }

    fn piece_in(&self, player: &Player, slot: Slot) -> Option<(&Item, Progression)> {
        let item_id = player.worn_in(slot)?;
        let item = self.items.iter().find(|item| item.id == item_id)?;
        let mut copies = self.copies.iter();
        let copy = copies.find(|copy| copy.equipped && copy.item_id == item_id);
        Some((item, copy.map(Progression::of).unwrap_or_default()))
    }

    /// The slots of the card. One still locked is there too, with its level: seeing a third
    /// ring come is what makes a player want to reach it.
    pub(super) fn on_card(&self, seat: &Seat<'_>, player: &Player) -> Vec<CardSlot> {
        let slots = SLOTS.into_iter().map(|slot| {
            let locked_until = locked_until(slot, player.level);
            let piece = self
                .piece_in(player, slot)
                .filter(|_| locked_until.is_none());
            CardSlot {
                label: seat.slot_label(slot),
                item: piece.map(|(item, copy)| CardItem {
                    name: item.name.clone(),
                    rarity: item.rarity.clone(),
                    upgrade: copy.upgrade,
                }),
                locked_until,
            }
        });
        slots.collect()
    }

    pub(super) fn in_words(&self, seat: &Seat<'_>, player: &Player) -> String {
        let written = |slot| {
            let (item, copy) = self.piece_in(player, slot)?;
            let name = named(item, copy.upgrade, |level| format!(" **+{level}**"));
            let enchantments = enchantment_names(&copy.enchantments, " · ");
            Some(if enchantments.is_empty() {
                name
            } else {
                format!("{name}\n{enchantments}")
            })
        };
        let first = |slot| written(slot).unwrap_or_else(|| seat.said("rpg_profile_no_item"));
        let mut lines = vec![seat.said_with(
            "rpg_profile_equipment_value",
            &[
                ("iWeapon", &seat.emojis.icon("rpgSword")),
                ("weapon", &first(Slot::Weapon)),
                ("iArmor", &seat.emojis.icon("rpgArmor")),
                ("armor", &first(Slot::Armor)),
            ],
        )];
        let accessories = SLOTS
            .into_iter()
            .filter(|slot| slot.family() == Slot::Accessory);
        lines.extend(accessories.map(|slot| {
            let label = seat.slot_label(slot);
            if let Some(locked) = seat.lock_on(slot, player.level) {
                return format!("🔒 {label} : *{locked}*");
            }
            let empty = || format!("*{}*", seat.said("rpg_profile_slot_empty"));
            let piece = written(slot).unwrap_or_else(empty);
            format!("{} {label} : {piece}", seat.emojis.icon("rpgAccessory"))
        }));
        lines.join("\n")
    }
}
