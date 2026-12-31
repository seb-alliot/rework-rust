//! The dungeons and the game under way. A game isn't taken up again: the screens that list
//! the dungeons end the one that was left open.
mod first_clear;
mod hall;
mod loot;
mod refusals;
mod run;
mod settlement;

pub use self::hall::{DUNGEONS, DungeonHall};

use self::{refusals::refuse, run::UnderWay, settlement::Settled};
use crate::fights::prize::Announced;
use discord_game_screens::{Route, Screen, Seat, View};
use discord_shared::checks::failures::Failed;
use guild_adventures::dungeons::{
    Barred, Halted, clear::FirstClear, entrance::enter, floor_fight, runs,
};
use guild_progression::{objectives::Objectives, quests::Objective, refusals::Stopped};

/// The game under way while it may still be played, the list of the dungeons otherwise.
pub struct CurrentDungeonScreen;

impl Screen for CurrentDungeonScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        match runs::under_way(seat).await? {
            Some(run) if !run.is_expired => Ok(run.view(seat, None).await?),
            _ => DungeonHall { page: 0 }.draw(seat).await,
        }
    }
}

/// `false` for a button that isn't about the dungeons.
pub async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    let first = route.part(0);
    let id = first.unwrap_or_default();
    let done = match route.action {
        "nav" if first == Some(DUNGEONS) => {
            let page = route.number(1);
            DungeonHall { page }.show(seat).await?;
            return Ok(true);
        }
        "dgenter" => enter(seat, id).await.map(|()| None),
        "dgfight" => {
            let floor = route.part(1).and_then(|floor| floor.parse().ok());
            fight(seat, id, floor.filter(|floor| *floor >= 0)).await
        }
        "dgleave" => runs::leave(seat, id)
            .await
            .map(|settlement| Some(settlement.view(seat, None))),
        _ => return Ok(false),
    };
    match done {
        Ok(Some(view)) => seat.show(view).await?,
        Ok(None) => CurrentDungeonScreen.show(seat).await?,
        Err(Halted::Barred(why)) => refuse(seat, why).await?,
        Err(Halted::Database(error)) => return Err(error.into()),
    }
    Ok(true)
}

/// Fights a floor; `None` when its game isn't there to be shown any more.
async fn fight(seat: &Seat<'_>, run_id: &str, floor: Option<i32>) -> Result<Option<View>, Halted> {
    let floor = floor.ok_or(Barred::Stale)?;
    let fight = floor_fight::fight(seat, run_id, floor).await?;
    if fight.gains.is_some() {
        // The boss fell, even if the game ends badly later.
        seat.count(Objective::BossKills, 1).await;
    }
    if let Some(settlement) = &fight.settlement {
        if let Some(prize) = &settlement.first {
            let first = FirstClear {
                dungeon: &settlement.dungeon,
                lang: seat.call.lang,
            };
            first.announce(seat, prize).await;
        }
        return Ok(Some(settlement.view(seat, Some(&fight))));
    }
    match runs::under_way(seat).await? {
        Some(run) => Ok(Some(run.view(seat, Some(&fight)).await?)),
        None => Ok(None),
    }
}
