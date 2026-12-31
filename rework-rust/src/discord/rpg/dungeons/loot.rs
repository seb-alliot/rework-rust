//! The items of a game, and the floors that gave them, as the screens tell them.
use crate::fights::FightTexts;
use discord_game_screens::Seat;
use guild_adventures::{
    dungeons::{
        floor_fight::FloorFight,
        loot::{Loot, Stack},
    },
    fights::{creatures::Prey, outcome::USUAL_ITEM},
};

const SHOWN_BLOWS: usize = 6;

pub(super) trait Labelled {
    fn label(&self) -> String;
}

impl Labelled for Loot {
    fn label(&self) -> String {
        let emoji = self.emoji.as_deref().unwrap_or(USUAL_ITEM);
        format!("{emoji} {}", self.item_name)
    }
}

impl Labelled for Stack {
    fn label(&self) -> String {
        let label = self.loot.label();
        if self.quantity > 1 {
            format!("{label} ×{}", self.quantity)
        } else {
            label
        }
    }
}

pub(super) trait Logged {
    /// The last blows of the floor.
    fn log(&self, seat: &Seat<'_>) -> String;
}

impl Logged for FloorFight {
    fn log(&self, seat: &Seat<'_>) -> String {
        seat.last_blows(&self.blows, &self.boss.signed(), SHOWN_BLOWS)
    }
}
