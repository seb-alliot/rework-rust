//! The items of the game: what they do, what they cost, and the form of those
//! of the server.
mod cards;
mod enchantments;
mod form;

use runique::prelude::*;

use super::Known;
use cards::Card;
use dashboard_frame::economy::game_items::Item;
use form::{COMMON, ItemForm, difficulties};
use page_difficulties::{Difficulties, Preview};
use tools::{page::filter_links::FilterLink, writing::translated_texts::text};

pub use form::item_without_zeros;

/// The kinds of items: what the bot calls them, what the filters and the form do.
const KINDS: [(&str, &str, &str, &str); 7] = [
    ("WEAPON", "🗡️", "eco_items_filter_weapon", "ecx_item_weapon"),
    ("ARMOR", "🦺", "eco_items_filter_armor", "ecx_item_armor"),
    (
        "ACCESSORY",
        "💍",
        "eco_items_filter_accessory",
        "ecx_item_accessory",
    ),
    ("POTION", "🧪", "eco_items_filter_potion", "ecx_item_potion"),
    (
        "MATERIAL",
        "⚒️",
        "eco_items_filter_material",
        "ecx_item_material",
    ),
    ("SCROLL", "🔮", "eco_items_filter_scroll", "ecx_item_scroll"),
    ("QUEST", "🔑", "eco_items_filter_quest", "ecx_item_quest"),
];

const RARITIES: [(&str, &str); 5] = [
    (COMMON, "eco_rarity_common"),
    ("UNCOMMON", "eco_rarity_uncommon"),
    ("RARE", "eco_rarity_rare"),
    ("EPIC", "eco_rarity_epic"),
    ("LEGENDARY", "eco_rarity_legendary"),
];

#[derive(Serialize)]
pub struct ItemsTab<'a> {
    /// `None` when the bot doesn't answer.
    list: Option<List<'a>>,
    form: Option<ItemForm<'a>>,
    /// The address with what is listed, once the form is closed.
    closes_to: String,
    adds: String,
    difficulty: Difficulties,
}

#[derive(Serialize)]
struct List<'a> {
    /// Only the kinds the server has.
    filters: Vec<FilterLink>,
    items: Vec<Card<'a>>,
}

/// `weapon, accessory`, in the language of the visitor.
fn kinds_named(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| text(name).to_lowercase())
        .collect::<Vec<_>>()
        .join(", ")
}

impl<'a> ItemsTab<'a> {
    pub fn of(known: &Known, items: Option<&'a [Item]>) -> Self {
        let edited = known.asked.edit.as_deref().and_then(|id| {
            let own = |item: &&Item| item.id == id && item.guild_id.is_some();
            items?.iter().find(own)
        });
        let is_written = known.may_manage && (edited.is_some() || known.asked.new.is_some());
        Self {
            form: is_written.then(|| ItemForm::of(edited, known)),
            closes_to: known.listing(""),
            adds: known.listing("new=1"),
            difficulty: difficulties(known),
            list: items.map(|items| List::of(items, known)),
        }
    }
}

impl<'a> List<'a> {
    fn of(items: &'a [Item], known: &Known) -> Self {
        let kinds: Vec<_> = KINDS
            .into_iter()
            .filter(|(id, ..)| items.iter().any(|item| item.kind == *id))
            .collect();
        let asked = known.asked.kind.as_deref();
        // A kind that is gone leads to every item.
        let open = asked.filter(|asked| kinds.iter().any(|(id, ..)| id == asked));
        let mut filters = vec![FilterLink {
            label: text("eco_bestiary_filter_all"),
            href: known.address.to_owned(),
            active: open.is_none(),
        }];
        filters.extend(kinds.into_iter().map(|(id, _, label, _)| FilterLink {
            label: text(label),
            href: format!("{}?kind={id}", known.address),
            active: open == Some(id),
        }));
        Self {
            filters,
            items: items
                .iter()
                .filter(|item| open.is_none_or(|open| item.kind == open))
                .map(|item| Card::of(item, known))
                .collect(),
        }
    }
}

/// What a level of the shop says before it is applied.
pub const DIFFICULTY: Preview = Preview {
    apply: "eco_bestiary_difficulty_confirm_apply",
    explains: "eco_shop_difficulty_confirm_desc",
    count: "eco_shop_difficulty_confirm_count",
    row: "eco_difficulty_preview_price",
    protected: "eco_difficulty_protected_items",
    applied: "api_ok_apply_rpg_shop_difficulty",
    untouched: Some("eco_shop_difficulty_toast_catalog_only"),
};
