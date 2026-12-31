//! Where the player is now: their climb, how it ended, or the first screen. What was
//! refused leads there, with the reason.
use discord_game_screens::{Screen, Seat};
use discord_shared::checks::failures::Failed;
use guild_economy::tower::climbs::{Climbing, Found, PlayedTower};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};
use runique::prelude::tracing;

use super::{HomeScreen, look::TowerLook};
use crate::climb::{ClimbScreen, ending};

/// The refusal that also tells the currency.
const TOO_DEAR: &str = "tower_refused_shards";

pub async fn show(seat: &Seat<'_>, note: &str) -> Result<(), Failed> {
    match seat.climb().await {
        Ok(Found::UnderWay(climb)) => ClimbScreen { climb: &climb }.show_after(seat, note).await,
        Ok(Found::Expired(settled)) => ending::show(seat, &settled, note).await,
        Ok(Found::Nothing) => HomeScreen.show_after(seat, note).await,
        Err(error) => seat.refuse(error.into()).await,
    }
}

/// A refusal in small under where they are; what broke is told apart.
pub async fn show_refused(seat: &Seat<'_>, why: Stopped) -> Result<(), Failed> {
    match why {
        Stopped::Refused(why) => show(seat, &refusal(seat, &why).await).await,
        broken @ Stopped::Database(_) => seat.refuse(broken).await,
    }
}

/// A refusal in words, with the currency of the server when it is about its price.
pub async fn refusal(seat: &Seat<'_>, why: &Refusal) -> String {
    let mut values = why.values();
    if why.text != TOO_DEAR {
        return seat.said_with(why.text, &values);
    }
    let shard = match PlayedTower::of_server(seat.db(), seat.guild_id()).await {
        Ok(tower) => seat.shard(&tower.rules()),
        Err(error) => {
            tracing::warn!(%error, "monnaie de la Tour non lue");
            seat.icon("rpgShard")
        }
    };
    values.push(("emoji", &shard));
    seat.said_with(why.text, &values)
}
