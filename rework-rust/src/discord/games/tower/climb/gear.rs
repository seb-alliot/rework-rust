//! What is worn in the Tower, and what a piece would change.
use discord_game_screens::{GameIcons, Seat};
use guild_rpg::tower::numbers::gear::{Gear, GearSet, Slot};

use super::names::{TowerNames, slot_icon};
use crate::home::look::percent;

/// Two numbers this close are the same one.
const SAME: f64 = 1e-9;

pub const fn worn_at(gear: &GearSet, slot: Slot) -> Option<&Gear> {
    match slot {
        Slot::Weapon => gear.weapon.as_ref(),
        Slot::Armor => gear.armor.as_ref(),
        Slot::Relic => gear.relic.as_ref(),
    }
}

/// How a number of a piece is written.
#[derive(Clone, Copy)]
enum Written {
    /// Beside its icon.
    Whole(&'static str),
    Share(&'static str),
    /// In a text of the bot: for a piece alone, then for a difference.
    Told(&'static str, &'static str),
}

/// The numbers of a piece, in the order they are written.
const fn numbers(gear: &Gear) -> [(f64, Written); 8] {
    [
        (gear.attack, Written::Whole("rpgAtk")),
        (gear.defense, Written::Whole("rpgDef")),
        (gear.max_health, Written::Whole("rpgHp")),
        (gear.speed, Written::Whole("rpgSpd")),
        (gear.critical_chance, Written::Share("rpgCrit")),
        (
            gear.lifesteal,
            Written::Told("tower_stat_lifesteal", "tower_diff_lifesteal"),
        ),
        (
            gear.thorns,
            Written::Told("tower_stat_thorns", "tower_diff_thorns"),
        ),
        (
            gear.armor_piercing,
            Written::Told("tower_stat_piercing", "tower_diff_piercing"),
        ),
    ]
}

pub trait GearTexts: TowerNames {
    /// The icon of the rarity of a piece.
    fn rarity_of(&self, gear: &Gear) -> String;

    /// What a piece gives.
    fn numbers_of(&self, gear: &Gear) -> String {
        let numbers = numbers(gear).into_iter();
        let numbers = numbers.filter(|(number, _)| *number != 0.0);
        let parts: Vec<String> = numbers
            .map(|(number, written)| match written {
                Written::Whole(icon) => format!("{} +{number}", self.icon(icon)),
                Written::Share(icon) => format!("{} +{}", self.icon(icon), percent(number)),
                Written::Told(text, _) => self.told(text, &[("value", &percent(number))]),
            })
            .collect();
        parts.join(" · ")
    }

    /// A piece in full, or that nothing is worn there.
    fn gear_line(&self, gear: Option<&Gear>) -> String {
        let Some(gear) = gear else {
            return format!("*{}*", self.told("tower_slot_empty", &[]));
        };
        let rarity = self.rarity_of(gear);
        let (icon, name) = (self.icon(slot_icon(gear.slot)), &gear.name);
        let numbers = self.numbers_of(gear);
        let perk = gear
            .perk
            .map(|perk| format!("\n-# {}", self.perk_line(perk)));
        let perk = perk.unwrap_or_default();
        format!("{rarity} {icon} **{name}** · {numbers}{perk}")
    }

    /// What `next` changes from the piece worn; empty when nothing does.
    fn gear_change(&self, next: &Gear, worn: Option<&Gear>) -> String {
        let worn = worn.map(numbers);
        let mut parts = Vec::new();
        for (at, (number, written)) in numbers(next).into_iter().enumerate() {
            let before = worn.map_or(0.0, |worn| worn[at].0);
            let change = number - before;
            if change.abs() < SAME {
                continue;
            }
            let sign = if change > 0.0 { '+' } else { '−' };
            let (whole, share) = (change.abs(), percent(change.abs()));
            parts.push(match written {
                Written::Whole(icon) => format!("{} {sign}{whole}", self.icon(icon)),
                Written::Share(icon) => format!("{} {sign}{share}", self.icon(icon)),
                Written::Told(_, text) => self.told(text, &[("value", &format!("{sign}{share}"))]),
            });
        }
        parts.join(" · ")
    }
}

impl GearTexts for Seat<'_> {
    fn rarity_of(&self, gear: &Gear) -> String {
        self.emojis.rarity(gear.rarity.name())
    }
}
