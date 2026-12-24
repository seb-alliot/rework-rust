//! What may fall, and how rare it is.
use runique::prelude::*;

use crate::{
    rules::{self, Range},
    saved::{GameItem, Kind},
};
use guild_drops::formulaires::item_field;
use pages_core::dashboard::shared::{
    discord::discord_text::{Piece, pieces},
    writing::translated_texts::{text, text_with},
};

/// The items of the game that may fall.
#[derive(Serialize)]
pub(super) struct Pool {
    groups: Vec<Rarity>,
    picked: Vec<Picked>,
    is_searched: bool,
    total: i64,
    least_weight: i64,
    /// What the shares must add up to.
    weight_total: i64,
    most: usize,
    full: String,
}

#[derive(Serialize)]
struct Rarity {
    label: String,
    items: Vec<Chip>,
}

#[derive(Serialize)]
struct Chip {
    id: String,
    name: String,
    /// As Discord writes it: the script shows it in the preview.
    emoji: String,
    drawn: Vec<Piece>,
    is_picked: bool,
}

/// As `drop_share` of `components/drops/kind_form.html` takes it.
#[derive(Serialize)]
pub struct Picked {
    /// The names of its two fields.
    id_field: String,
    weight_field: String,
    id: String,
    name: String,
    emoji: String,
    weight: i64,
    weight_range: Range,
    /// What a screen reader says of its field.
    weight_label: String,
}

impl Pool {
    pub(super) fn of(saved: &Kind, catalogue: &[GameItem]) -> Self {
        let rank = |item: &GameItem| {
            let rarity = item.rarity.as_deref().unwrap_or(rules::RARITIES[0].0);
            rules::RARITIES
                .iter()
                .position(|(key, _)| *key == rarity)
                .unwrap_or(0)
        };
        let mut sorted: Vec<_> = catalogue.iter().collect();
        sorted.sort_by_cached_key(|item| (rank(item), item.name.to_lowercase()));

        // A rarity the page doesn't know keeps its own group, among the common ones.
        let mut groups: Vec<(String, Rarity)> = Vec::new();
        for item in sorted {
            let rarity = item.rarity.as_deref().unwrap_or(rules::RARITIES[0].0);
            let chip = Chip {
                id: item.id.clone(),
                name: item.name.clone(),
                emoji: item.emoji.clone(),
                drawn: pieces(&item.emoji),
                is_picked: saved.items.iter().any(|chance| chance.item_id == item.id),
            };
            match groups.last_mut() {
                Some((key, group)) if key.as_str() == rarity => group.items.push(chip),
                _ => groups.push((
                    rarity.to_owned(),
                    Rarity {
                        label: rarity_name(rarity),
                        items: vec![chip],
                    },
                )),
            }
        }

        let picked = saved.items.iter().enumerate().map(|(at, chance)| {
            let item = catalogue.iter().find(|item| item.id == chance.item_id);
            Picked::of(at, &chance.item_id, item, chance.weight)
        });
        Self {
            groups: groups.into_iter().map(|(_, group)| group).collect(),
            picked: picked.collect(),
            is_searched: catalogue.len() > rules::ITEM_SEARCH_FROM,
            total: saved.items.iter().map(|chance| chance.weight).sum(),
            least_weight: rules::ITEM_WEIGHT.min,
            weight_total: rules::ITEM_WEIGHT_TOTAL,
            most: rules::ITEM_POOL_MOST,
            full: text_with(
                "drop_item_pool_full",
                &[("max", &rules::ITEM_POOL_MOST.to_string())],
            ),
        }
    }
}

impl Picked {
    /// The line `at`. `item`: `None` for one the catalogue no longer has.
    pub fn of(at: usize, id: &str, item: Option<&GameItem>, weight: i64) -> Self {
        let name = item.map_or_else(|| text("drop_item_unknown"), |item| item.name.clone());
        Self {
            id_field: item_field(at, "id"),
            weight_field: item_field(at, "weight"),
            id: id.to_owned(),
            emoji: item.map(|item| item.emoji.clone()).unwrap_or_default(),
            weight,
            weight_range: rules::ITEM_WEIGHT,
            weight_label: text_with("drop_item_weight_label", &[("item", &name)]),
            name,
        }
    }
}

/// The name of a rarity, or its key for one the page doesn't know.
fn rarity_name(rarity: &str) -> String {
    rules::RARITIES
        .iter()
        .find(|(key, _)| *key == rarity)
        .map_or_else(|| rarity.to_owned(), |&(_, name)| text(name))
}
