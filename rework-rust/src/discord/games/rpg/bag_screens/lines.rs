//! The lines of the bag: the plain copies of an item together, then each forged or
//! enchanted one by itself, since they don't share how they were worked on.
use std::cmp::Reverse;

use runique::prelude::HashSet;

use super::item_texts::{ItemTexts, enchantment_names};
use base_writing::format::name_sort_key;
use discord_game_screens::{Piece, Seat};
use entities_games::{
    rpg_item::Model as Item, rpg_item_instance::Model as ForgedCopy, rpg_profile::Model as Player,
};
use guild_progression::players::{copies::Progression, slots::Wears};

pub(super) struct Line<'a> {
    pub(super) item: &'a Item,
    /// The forged copy; `None` for the plain ones.
    copy: Option<(&'a str, Progression)>,
    count: i32,
    is_worn: bool,
    /// The item has forged copies: the line says which ones it shows.
    is_mixed: bool,
}

/// The lines of a bag, those of `category` only.
pub(super) fn lines_of<'a>(
    bag: &'a [(Item, i32)],
    copies: &'a [ForgedCopy],
    player: &Player,
    category: Option<&str>,
) -> Vec<Line<'a>> {
    let mut lines = Vec::new();
    let shown = bag
        .iter()
        .filter(|(item, _)| category.is_none_or(|category| item.kind == category));
    for (item, quantity) in shown {
        let forged: Vec<&ForgedCopy> = copies
            .iter()
            .filter(|copy| copy.item_id == item.id)
            .take(usize::try_from(*quantity).unwrap_or(0))
            .collect();
        let is_worn = player.slot_of(&item.id).is_some();
        let is_mixed = !forged.is_empty();
        let plain = quantity - i32::try_from(forged.len()).unwrap_or(i32::MAX);
        if plain > 0 {
            lines.push(Line {
                item,
                copy: None,
                count: plain,
                is_worn: is_worn && !forged.iter().any(|copy| copy.equipped),
                is_mixed,
            });
        }
        lines.extend(forged.into_iter().map(|copy| Line {
            item,
            copy: Some((copy.id.as_str(), Progression::of(copy))),
            count: 1,
            is_worn: is_worn && copy.equipped,
            is_mixed,
        }));
    }
    lines
}

/// The favourites first, then what is worn, what is drunk, what is worked on.
pub(super) fn sort(lines: &mut [Line<'_>], favorites: &HashSet<&str>) {
    let place = |kind: &str| match kind {
        "WEAPON" => 0,
        "ARMOR" => 1,
        "ACCESSORY" => 2,
        "POTION" => 3,
        "SCROLL" => 4,
        "MATERIAL" => 5,
        _ => 9,
    };
    lines.sort_by_cached_key(|line| {
        let item = line.item;
        let upgrade = line.copy.as_ref().map_or(-1, |(_, copy)| copy.upgrade);
        (
            !favorites.contains(item.id.as_str()),
            place(&item.kind),
            Reverse(item.level_required),
            name_sort_key(&item.name),
            Reverse(upgrade),
        )
    });
}

/// Tells the copies of a same item apart: without it, a plain one and an enchanted one
/// have the same name. The forge is already in it.
pub(super) fn kind_tag(seat: &Seat<'_>, copy: Option<&Progression>) -> String {
    match copy {
        None => seat.said("rpg_inventory_plain_tag"),
        Some(copy) if !copy.enchantments.is_empty() => seat.said("rpg_inventory_enchanted_tag"),
        Some(_) => String::new(),
    }
}

impl<'a> Line<'a> {
    pub(super) fn piece(&self) -> Piece<'a> {
        match self.copy {
            Some((copy_id, _)) => Piece::Copy(copy_id),
            None => Piece::Plain(&self.item.id),
        }
    }

    pub(super) fn written(&self, seat: &Seat<'_>, level: i32, is_favorite: bool) -> String {
        let item = self.item;
        let copy = self.copy.as_ref().map(|(_, copy)| copy);
        let star = if is_favorite { "⭐ " } else { "" };
        let mut head = format!("{star}{} **{}**", item.emoji, item.name);
        if let Some(copy) = copy.filter(|copy| copy.upgrade > 0) {
            head.push_str(&format!(" **+{}**", copy.upgrade));
        }
        head.push_str(&format!(" ×{}", self.count));
        if self.is_mixed {
            head.push_str(&kind_tag(seat, copy));
        }
        if self.is_worn {
            head.push(' ');
            head.push_str(&seat.said("rpg_inventory_equipped_tag"));
        }
        let mut about = format!("-# {} ", seat.rarity_and_kind(item));
        if item.level_required > 0 {
            let warning = if level < item.level_required {
                "⚠️ "
            } else {
                ""
            };
            let asked = seat.said_number("rpg_item_level_required", "level", item.level_required);
            about.push_str(&format!("· {warning}{asked}"));
        }
        let enchantments = copy.map_or_else(String::new, |copy| {
            enchantment_names(&copy.enchantments, " · ")
        });
        let mut written = vec![head, enchantments, seat.numbers_of(item), about];
        written.retain(|line| !line.is_empty());
        written.join("\n")
    }
}
