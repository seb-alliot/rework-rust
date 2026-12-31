//! What the list and the sheet write the same way.
use crate::bag_screens::item_texts::ItemTexts;
use discord_game_screens::Seat;
use entities_games::rpg_item::Model as Item;
use guild_adventures::catalog::{Entry, Source};

pub(super) trait CatalogTexts {
    fn source_label(&self, source: Source) -> String;

    /// What sets apart an item no usual source gives: nobody can go and get it at will.
    fn mark_of(&self, entry: &Entry) -> Option<String>;

    /// Its rarity, its type, and the level it asks.
    fn kind_and_level(&self, item: &Item) -> String;

    /// The victories it is, or was, the prize of. `listed` writes several names.
    fn victories(&self, entry: &Entry, listed: fn(&[String]) -> String) -> Vec<String>;
}

impl CatalogTexts for Seat<'_> {
    fn source_label(&self, source: Source) -> String {
        self.said(match source {
            Source::All => "rpg_itembook_source_all",
            Source::Shop => "rpg_itembook_source_shop",
            Source::Creature => "rpg_itembook_source_monster",
            Source::Boss => "rpg_itembook_source_boss",
            Source::Craft => "rpg_itembook_source_craft",
            Source::Unique => "rpg_itembook_source_unique",
            Source::Unavailable => "rpg_itembook_source_unavailable",
        })
    }

    fn mark_of(&self, entry: &Entry) -> Option<String> {
        let (mark, source) = if entry.is_unique() {
            ("✨", Source::Unique)
        } else if entry.is_unavailable() {
            ("⛔", Source::Unavailable)
        } else {
            return None;
        };
        Some(format!("{mark} **{}**", self.source_label(source)))
    }

    fn kind_and_level(&self, item: &Item) -> String {
        let mut told = self.rarity_and_kind(item);
        if item.level_required > 0 {
            let text = "rpg_item_level_required";
            told.push_str(" · ");
            told.push_str(&self.said_number(text, "level", item.level_required));
        }
        told
    }

    fn victories(&self, entry: &Entry, listed: fn(&[String]) -> String) -> Vec<String> {
        let victories = [
            ("🏆", "rpg_itembook_first_kill", &entry.first_victories),
            (
                "🏅",
                "rpg_itembook_first_kill_claimed",
                &entry.taken_victories,
            ),
        ];
        let victories = victories
            .into_iter()
            .filter(|(.., names)| !names.is_empty());
        victories
            .map(|(mark, text, names)| {
                let told = self.said_with(text, &[("names", &listed(names))]);
                format!("{mark} {told}")
            })
            .collect()
    }
}
