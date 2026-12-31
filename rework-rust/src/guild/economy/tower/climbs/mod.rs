//! The climbs of the Tower: opened, played, settled, taken back once left idle
//! (`rpgTowerService.ts`).
//!
//! [`Climbing`] is all a player does there. The rules of the game are in
//! `guild_rpg::tower`; a climb is kept as the TypeScript bot keeps it.
mod act;
pub mod clan_week;
mod discoveries;
mod ending;
mod enter;
mod entry;
mod ghosts;
pub mod idle;
pub mod podium;
pub mod record;
mod settlement;
mod tower_played;
mod under_way;

use runique::prelude::*;

pub use self::{
    act::Acted,
    discoveries::HiddenRoom,
    ending::{Ending, Milestone, Settlement},
    enter::Ascent,
    entry::{Entry, upgrade_levels},
    tower_played::PlayedTower,
    under_way::{Found, Mode, UnderWay},
};
use base_database::db::{create_or_change, read_column};
use base_scheduling::time_zones::zone_of;
use entities_games::rpg_tower_profile as climber;
use entities_servers::guild;
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};
use guild_rpg::tower::engine::{self, Action, MOST_POTIONS};
pub(super) use tower_played::clan_settings_of;

const ACTIVE: &str = "ACTIVE";

/// What a player does in the Tower. A refusal holds the text the screen says; the price in
/// shards leaves out the `{emoji}` of the currency, which the screen knows.
pub trait Climbing: Playing {
    /// Their row in the Tower, created the first time.
    fn climber(&self) -> impl Future<Output = Result<climber::Model, DbErr>> + Send {
        climber_of(self)
    }

    /// Their climb. Left idle for too long, it is settled here.
    fn climb(&self) -> impl Future<Output = Result<Found, DbErr>> + Send {
        under_way::find(self)
    }

    /// What they would enter `tower` with. On equal terms, only the class counts.
    fn entry(
        &self,
        tower: &PlayedTower,
        on_equal_terms: bool,
    ) -> impl Future<Output = Result<Entry, DbErr>> + Send {
        entry::of(self, tower, on_equal_terms)
    }

    fn enter(&self, ascent: Ascent) -> impl Future<Output = Result<UnderWay, Stopped>> + Send {
        enter::enter(self, ascent)
    }

    /// Plays an action on the climb as it was at `version`: an old button plays nothing.
    fn act(
        &self,
        version: i32,
        action: &Action,
    ) -> impl Future<Output = Result<Acted, Stopped>> + Send {
        act::act(self, version, action)
    }

    /// Leaves the Tower, never in the middle of a fight.
    fn leave(&self, version: i32) -> impl Future<Output = Result<Settlement, Stopped>> + Send {
        act::leave(self, version)
    }

    /// How a climb ended while they were away, given once.
    fn take_settlement(&self) -> impl Future<Output = Result<Option<Settlement>, DbErr>> + Send {
        idle::take_kept(self)
    }

    /// The trapped rooms they already met, for their guide.
    fn hidden_rooms(&self) -> impl Future<Output = Result<Vec<HiddenRoom>, DbErr>> + Send {
        discoveries::known(self)
    }

    /// Whether they played the climb of the day.
    fn has_played_today(&self) -> impl Future<Output = Result<bool, DbErr>> + Send {
        async move {
            let day = day_of(self.db(), self.guild_id()).await?.to_string();
            enter::has_played(self.db(), &self.climber().await?.id, Mode::Daily, &day).await
        }
    }
}

impl<P: Playing> Climbing for P {}

async fn climber_of(player: &impl Playing) -> Result<climber::Model, DbErr> {
    let (db, data_id, user_id) = (player.db(), player.data_id(), player.user_id());
    let known = search!(climber::Entity => GuildId eq data_id, UserId eq user_id);
    if let Some(known) = known.first(db).await? {
        return Ok(known);
    }
    let row = climber::ActiveModel {
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        ..<climber::ActiveModel as Default>::default()
    };
    let key = [climber::Column::GuildId, climber::Column::UserId];
    create_or_change(db, row, &key).await
}

/// The day on the clock of the server, written `2026-09-28` as the climbs of the day keep it.
pub async fn day_of(db: &ADb, guild_id: &str) -> Result<NaiveDate, DbErr> {
    let owner = (guild::Column::Id, guild_id);
    let zone = read_column::<guild::Entity, String>(db, guild::Column::Timezone, owner).await?;
    let zone = zone_of(zone.as_deref());
    Ok(Utc::now().with_timezone(&zone).date_naive())
}

fn unreadable(error: serde_json::Error) -> DbErr {
    DbErr::Json(error.to_string())
}

fn refused(text: &'static str) -> Refusal {
    Refusal::of(text, &[])
}

/// What the engine refuses, in the texts of the bot.
fn refused_action(refusal: engine::Refusal) -> Refusal {
    use engine::Refusal as Why;
    refused(match refusal {
        Why::PotionsFull => {
            let most = [("max", i64::from(MOST_POTIONS))];
            return Refusal::counting("tower_refused_potions_full", &most);
        }
        Why::WrongPhase | Why::BadChoice => "tower_refused_stale",
        Why::SkillCooldown => "tower_refused_cooldown",
        Why::NoPotion => "tower_refused_no_potion",
        Why::HpFull => "tower_refused_hp_full",
        Why::NoGold => "tower_refused_no_gold",
        Why::SoldOut => "tower_refused_sold_out",
        Why::NoFlee => "tower_refused_no_flee",
        Why::NoReroll => "tower_refused_no_reroll",
        Why::NoGear => "tower_refused_no_gear",
        Why::StairsLocked => "tower_refused_stairs_locked",
        Why::GateLocked => "tower_refused_gate_locked",
        Why::NoAuto => "tower_refused_no_auto",
        Why::FountainDry => "tower_refused_fountain_dry",
    })
}
