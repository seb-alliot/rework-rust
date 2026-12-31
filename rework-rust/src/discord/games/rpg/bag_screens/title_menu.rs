//! The titles a player may wear, for the sheet of their character and their bag.
use runique::prelude::NaiveDateTime;

use base_discord::requests::messages::{
    components::Component,
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Seat};
use entities_games::rpg_title::Model as Title;

/// What `rpg:` calls the menu, followed by the screen to come back to.
pub const WEAR_TITLE: &str = "titleselect";
/// The choice that wears none.
pub const NO_TITLE: &str = "none";
/// What the bag calls itself there.
pub const FROM_BAG: &str = "inventory";

/// Discord takes 25 choices, the first of which wears none.
const MOST_TITLES: usize = 24;
const LONGEST_LABEL: usize = 100;

pub trait TitleMenu {
    /// What a title adds, with icons; empty when it adds nothing.
    fn bonuses_of(&self, title: &Title) -> String;

    /// The menu, `None` without a title. `origin` is the screen it is on.
    fn titles_row(
        &self,
        owned: &[(Title, NaiveDateTime)],
        worn_id: Option<&str>,
        origin: &str,
    ) -> Option<Component>;
}

/// The bonuses of a title that aren't zero: an icon, the key of a text, how it is written.
fn bonuses(title: &Title) -> impl Iterator<Item = (&'static str, &'static str, String)> {
    let numbers = [
        ("rpgAtk", "rpg_title_stat_atk", title.attack_bonus, ""),
        ("rpgDef", "rpg_title_stat_def", title.defense_bonus, ""),
        ("rpgSpd", "rpg_title_stat_spd", title.speed_bonus, ""),
        ("rpgHp", "rpg_title_stat_hp", title.health_bonus, ""),
        ("rpgCrit", "rpg_title_stat_crit", title.crit_bonus, " %"),
    ];
    let numbers = numbers.into_iter().filter(|(.., number, _)| *number > 0);
    numbers.map(|(icon, text, number, unit)| (icon, text, format!("+{number}{unit}")))
}

impl TitleMenu for Seat<'_> {
    fn bonuses_of(&self, title: &Title) -> String {
        let written: Vec<String> = bonuses(title)
            .map(|(icon, _, bonus)| format!("{} {bonus}", self.emojis.icon(icon)))
            .collect();
        written.join("  ")
    }

    fn titles_row(
        &self,
        owned: &[(Title, NaiveDateTime)],
        worn_id: Option<&str>,
        origin: &str,
    ) -> Option<Component> {
        if owned.is_empty() {
            return None;
        }
        // The one worn first: past the last choice, the menu would look as if none were.
        let mut titles: Vec<&Title> = owned.iter().map(|(title, _)| title).collect();
        titles.sort_by_key(|title| Some(title.id.as_str()) != worn_id);
        let none = Choice {
            label: self.said("rpg_character_title_remove"),
            value: NO_TITLE.to_string(),
            is_chosen: worn_id.is_none(),
            ..Choice::default()
        };
        let titles = titles.into_iter().take(MOST_TITLES).map(|title| {
            // A menu shows no emoji of the bot in a description: words, then.
            let written: Vec<String> = bonuses(title)
                .map(|(_, text, bonus)| format!("{} {bonus}", self.said(text)))
                .collect();
            let bonuses = written.join(" · ").as_description();
            Choice {
                label: title.name.shortened(LONGEST_LABEL),
                value: title.id.clone(),
                description: bonuses.or_else(|| title.description.as_description()),
                emoji: None,
                is_chosen: Some(title.id.as_str()) == worn_id,
            }
        });
        let choices = std::iter::once(none).chain(titles).collect();
        let asked = Asked::one(
            Rpg::id(self, WEAR_TITLE, &[origin]),
            self.said("rpg_character_title_placeholder"),
        );
        Some(Component::menu(Menu::of_choices(asked, choices)))
    }
}
