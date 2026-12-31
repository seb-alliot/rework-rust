//! A dungeon, floor after floor, and what is won there (`rpgDungeonService.ts`,
//! `rpgDungeonPolicy.ts`).
//!
//! The bosses come one after the other and the health doesn't recover between them. All they
//! leave waits on the game until the player goes out; a defeat loses it. A game is played in
//! one go: going out ends it, and staying idle too long is a defeat.
pub mod clear;
pub mod entrance;
pub mod floor_fight;
pub mod floors;
pub mod hall;
pub mod loot;
pub mod runs;
pub mod settlement;

use runique::prelude::*;

/// With this health or less a floor would be lost before it starts.
const WEAKNESS: i32 = 10;

/// Why the dungeon refuses a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barred {
    /// The dungeon or the game doesn't exist any more.
    Gone,
    Disabled,
    /// A floor lost its boss.
    Broken,
    /// Under this level.
    Level(i32),
    /// Until then.
    Resting(NaiveDateTime),
    Tired {
        energy: i32,
        cost: i32,
    },
    Weak,
    /// A game is under way already.
    Inside,
    /// Idle for more than these minutes: the game is lost.
    Expired(i32),
    /// The button of an old screen.
    Stale,
}

/// Why an action in a dungeon didn't happen.
#[derive(Debug)]
pub enum Halted {
    Barred(Barred),
    Database(DbErr),
}

impl From<Barred> for Halted {
    fn from(why: Barred) -> Self {
        Self::Barred(why)
    }
}

impl From<DbErr> for Halted {
    fn from(error: DbErr) -> Self {
        Self::Database(error)
    }
}
