//! The climb a player is in, and what becomes of one left idle.
use std::ops::ControlFlow;

use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{ACTIVE, Climbing, Ending, PlayedTower, Settlement, refused, unreadable};
use base_database::db::now;
use entities_games::rpg_tower_run as run;
use guild_progression::{players::Playing, refusals::Stopped};
use guild_rpg::tower::engine::state::{ClimbState, Phase};

/// When the bot started, to a few minutes: the sweep reads it soon after. The time it was
/// off isn't idleness, or a long restart would kill whoever was in a fight.
static STARTED: LazyLock<NaiveDateTime> = LazyLock::new(now);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Classic,
    /// The climb of the day, the same for the whole server.
    Daily,
    Clan,
}

impl Mode {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Classic => "CLASSIC",
            Self::Daily => "DAILY",
            Self::Clan => "CLAN",
        }
    }

    pub fn of(run: &run::Model) -> Self {
        match run.mode.as_str() {
            "DAILY" => Self::Daily,
            "CLAN" => Self::Clan,
            _ => Self::Classic,
        }
    }
}

/// A climb read to be played or shown.
pub struct UnderWay {
    /// Its row, whose `state` was moved into `climb`.
    pub run: run::Model,
    pub climb: ClimbState,
    pub tower: PlayedTower,
}

pub enum Found {
    Nothing,
    UnderWay(Box<UnderWay>),
    /// It had been idle for too long, and was just settled.
    Expired(Box<Settlement>),
}

impl UnderWay {
    pub(super) fn read(mut run: run::Model, tower: PlayedTower) -> Result<Self, DbErr> {
        let climb = serde_json::from_value(run.state.take()).map_err(unreadable)?;
        Ok(Self { run, climb, tower })
    }

    pub fn mode(&self) -> Mode {
        Mode::of(&self.run)
    }

    /// How an idle climb ends: closing Discord must not save anyone from a fight.
    pub(super) fn idle_ending(&self) -> Ending {
        if self.climb.phase == Phase::Combat {
            Ending::Dead
        } else {
            Ending::Left
        }
    }
}

/// The last instant an action must have been played at, for a climb not to be idle.
/// `None` while the bot hasn't run for long enough to tell.
pub(super) fn idle_before(tower: &PlayedTower) -> Option<NaiveDateTime> {
    let limit = now() - TimeDelta::minutes(i64::from(tower.rules().idle_timeout_minutes));
    (*STARTED < limit).then_some(limit)
}

pub(super) async fn find(player: &impl Playing) -> Result<Found, DbErr> {
    let (db, data_id, user_id) = (player.db(), player.data_id(), player.user_id());
    let run = search!(run::Entity =>
        GuildId eq data_id, UserId eq user_id, Status eq ACTIVE, desc StartedAt)
    .first(db)
    .await?;
    let Some(run) = run else {
        return Ok(Found::Nothing);
    };
    let tower = PlayedTower::of_mode(db, player.guild_id(), Mode::of(&run)).await?;
    let is_idle = idle_before(&tower).is_some_and(|limit| run.last_action_at < limit);
    let climb = UnderWay::read(run, tower)?;
    if !is_idle {
        return Ok(Found::UnderWay(Box::new(climb)));
    }
    let settled = Box::pin(climb.settle(player, climb.idle_ending(), true)).await?;
    Ok(Found::Expired(Box::new(settled)))
}

/// The climb an action is for, as it was at `version`. Settled when it had been idle.
pub(super) async fn at_version(
    player: &impl Playing,
    version: i32,
) -> Result<ControlFlow<Settlement, UnderWay>, Stopped> {
    match player.climb().await? {
        Found::Expired(settled) => Ok(ControlFlow::Break(*settled)),
        Found::Nothing => Err(refused("tower_refused_no_run").into()),
        Found::UnderWay(climb) if climb.run.version != version => {
            Err(refused("tower_refused_stale").into())
        }
        Found::UnderWay(climb) => Ok(ControlFlow::Continue(*climb)),
    }
}
