//! The assaults on the boss of the raid: what a member may still do, the blow itself, what
//! their team earns, and the best strikers (`rpgRaidService.ts`).
//!
//! [`Raiding`] is what a player does there. The fight is in `guild_rpg::raids`.
mod allowance;
mod rewards;
mod screen;
mod standings;
mod striking;
mod teams;

use runique::prelude::*;

pub use self::{
    allowance::{Allowance, UnderWay},
    rewards::{Rewarding, Share},
    screen::{Engaged, RaidNow},
    standings::{Slayers, Standings, StrikerLine, standings},
    striking::{Blow, Report},
};
use entities_games::{
    economy_config::Model as Settings,
    rpg_raid::{self as raid, Model as Raid},
};
use guild_progression::{players::Playing, refusals::Stopped};

const OPEN: &str = "OPEN";
const SCHEDULED: &str = "SCHEDULED";

pub trait Raiding: Playing {
    /// Strikes the boss of their team.
    fn strike(&self) -> impl Future<Output = Result<Report, Stopped>> + Send {
        striking::strike(self)
    }

    /// The raid as their own screen shows it.
    fn raid(&self) -> impl Future<Output = Result<RaidNow, DbErr>> + Send {
        screen::read(self)
    }
}

impl<P: Playing> Raiding for P {}

/// Whether the server fights raids at all.
pub fn are_on(settings: &Settings) -> bool {
    settings.enabled && settings.raid_enabled
}

/// The raid under way, its hour past or not: only the clock of the bot closes it.
pub async fn open_raid(db: &ADb, data_id: &str) -> Result<Option<Raid>, DbErr> {
    search!(raid::Entity => GuildId eq data_id, Status eq OPEN, desc OpensAt)
        .first(db)
        .await
}

/// The next one, when it is planned.
pub async fn planned_raid(db: &ADb, data_id: &str) -> Result<Option<Raid>, DbErr> {
    search!(raid::Entity => GuildId eq data_id, Status eq SCHEDULED, asc OpensAt)
        .first(db)
        .await
}
