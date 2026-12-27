//! The items, the recipes and the fish.
pub(super) mod fish;
pub(super) mod fish_book_reward;
pub(super) mod given_item;
pub(super) mod item;
pub(super) mod recipe;

/// How rare an item or a fish is, the most common first.
const RARITIES: [&str; 5] = ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY"];
