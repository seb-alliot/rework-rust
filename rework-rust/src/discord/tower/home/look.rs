//! What every screen of the Tower writes the same way: its title, its icons, its currency,
//! its floors.
use std::fmt::Display;

use base_discord::requests::messages::components::{Button, Style};
use discord_game_screens::{GameIcons, GameText, Panel, Seat, Tower};
use guild_economy::tower::settings::TowerRules;
use guild_rpg::chance::js_numbers::rounded;
use runique::prelude::NaiveDateTime;

const LONGEST_LABEL: usize = 80;

pub trait TowerLook {
    /// The emoji the bot knows as `name`.
    fn icon(&self, name: &str) -> String;

    /// A text of the bot, whose values are written as they show.
    fn told(&self, text: &str, values: &[(&str, &dyn Display)]) -> String;

    /// A button; `emoji` as a message writes it, empty for none.
    fn labelled(&self, style: Style, looks: (&str, &str), action: &str, rest: &[&str]) -> Button;

    /// The emoji a server chose, or the icon of the bot when it left it empty.
    fn icon_or(&self, chosen: &str, name: &str) -> String {
        if chosen.is_empty() {
            self.icon(name)
        } else {
            chosen.to_string()
        }
    }

    fn coin(&self) -> String {
        self.icon("coins")
    }

    fn shard(&self, rules: &TowerRules<'_>) -> String {
        self.icon_or(rules.currency_emoji, "rpgShard")
    }

    /// The first line of a screen; `about` is empty on the first one.
    fn header(&self, rules: &TowerRules<'_>, about: &str) -> String {
        let (icon, name) = (self.icon_or(rules.emoji, "rpgTower"), rules.name);
        let about = if about.is_empty() {
            String::new()
        } else {
            format!(" · {about}")
        };
        format!("## {icon} {name}{about}")
    }

    /// `Floor 7 · Crypt`, or `Floor 7` for one without a name.
    fn floor_title(&self, floor: i32, name: &str) -> String {
        if name.is_empty() {
            self.told("tower_floor", &[("floor", &floor)])
        } else {
            self.told("tower_floor_named", &[("floor", &floor), ("name", &name)])
        }
    }

    /// A place in a ranking, the first being one.
    fn place(&self, place: usize) -> String {
        match place {
            1..=3 => self.icon(&format!("rank{place}")),
            _ => format!("**{place}.**"),
        }
    }
}

impl TowerLook for Seat<'_> {
    fn icon(&self, name: &str) -> String {
        self.emojis.icon(name)
    }

    fn told(&self, text: &str, values: &[(&str, &dyn Display)]) -> String {
        let values = values.iter();
        let values: Vec<(&str, String)> = values
            .map(|(name, value)| (*name, value.to_string()))
            .collect();
        let values: Vec<(&str, &str)> = values
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        self.said_with(text, &values)
    }

    fn labelled(
        &self,
        style: Style,
        (emoji, label): (&str, &str),
        action: &str,
        rest: &[&str],
    ) -> Button {
        let id = Tower::id(self, action, rest);
        Button::new(style, id, label.shortened(LONGEST_LABEL)).with_emoji(emoji)
    }
}

/// A share as a whole percentage.
pub fn percent(share: f64) -> String {
    format!("{}%", rounded(share * 100.0))
}

/// A date each reader sees on their own clock, in full.
pub fn on_their_clock(date: NaiveDateTime) -> String {
    format!("<t:{}:F>", date.and_utc().timestamp())
}
