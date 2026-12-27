//! The top of the tab: which tower is open, and whether it is on.
use std::borrow::Cow;

use runique::prelude::*;

use super::{
    Tower,
    clan::ClanTower,
    navigation::{self, Place},
};
use crate::Known;
use tools::{
    discord::discord_text::{Piece, pieces},
    figures::measures::PageTab,
    writing::translated_texts::text,
};

#[derive(Serialize)]
pub(super) struct Header<'a> {
    emoji: Vec<Piece>,
    /// Without an emoji.
    icon: &'static str,
    name: Cow<'a, str>,
    /// What it is called without a name of its own.
    usual_name: String,
    description: String,
    /// Said while it is on, and while it is off.
    states: [String; 2],
    is_on: bool,
    is_clan: bool,
    switch_label: String,
    /// Shown while the clans have their tower. Empty when it can't be read.
    towers: Vec<PageTab>,
    has_clan_tower: bool,
}

impl<'a> Header<'a> {
    pub(super) fn of(
        place: &Place,
        tower: &'a Tower,
        clan: Option<&'a ClanTower>,
        known: &Known,
    ) -> Self {
        let towers = navigation::towers(place, clan, known.address);
        let has_clan_tower = clan.is_some_and(|clan| clan.settings.enabled);
        if let Some(clan) = clan.filter(|_| place.is_clan) {
            return Self {
                emoji: Vec::new(),
                icon: "users",
                name: or_text(&clan.settings.name, "eco_clan_tower_title"),
                usual_name: text("eco_clan_tower_title"),
                description: text("eco_clan_tower_short_desc"),
                states: ["eco_tower_daily_on", "eco_tower_daily_off"].map(text),
                is_on: clan.settings.enabled,
                is_clan: true,
                switch_label: text("eco_clan_tower_title"),
                towers,
                has_clan_tower,
            };
        }
        let settings = &tower.settings;
        Self {
            emoji: pieces(&settings.emoji),
            icon: "building",
            name: or_text(&settings.name, "eco_tower_title"),
            usual_name: text("eco_tower_title"),
            description: text("eco_tower_short_desc"),
            states: ["eco_tower_open", "eco_tower_closed"].map(text),
            is_on: settings.enabled,
            is_clan: false,
            switch_label: text("eco_tower_toggle_aria"),
            towers,
            has_clan_tower,
        }
    }
}

fn or_text<'a>(value: &'a str, usual: &str) -> Cow<'a, str> {
    if value.is_empty() {
        text(usual).into()
    } else {
        value.into()
    }
}
