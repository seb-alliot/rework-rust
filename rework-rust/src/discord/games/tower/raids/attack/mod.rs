//! An assault on the boss, from its announcement or from `/rpg`.
mod report;
mod screen;
pub mod teams;

pub use self::screen::{RAID, RaidScreen};

use runique::prelude::*;

use base_discord::requests::messages::{Embed, Message};
use discord_game_screens::{Route, Screen, Seat, View};
use discord_shared::{checks::failures::Failed, screens::embeds, sending::calls::ComponentCall};
use guild_economy::raids::assaults::Raiding;
use guild_progression::{players::Playing, refusals::Stopped};

/// The action of the button of `/rpg`.
const ATTACK: &str = "raidattack";

/// The button of the announcement: only who strikes sees what it did.
pub async fn from_announcement(pressed: &ComponentCall) -> Result<(), Failed> {
    if pressed.guild_id.is_none() {
        return Ok(());
    }
    pressed.answer_later_privately().await?;
    let Some(seat) = Seat::of(pressed).await? else {
        return Ok(());
    };
    let embed = match seat.strike().await {
        Ok(report) => report::embed(&seat, &report),
        Err(why) => failure(&seat, why).await,
    };
    pressed.edit_answer(&Message::embed(embed)).await
}

/// `false` for a button of `/rpg` that isn't about the raid.
pub async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    match route.action {
        "nav" if route.part(0) == Some(RAID) => RaidScreen.show(seat).await?,
        ATTACK => attack(seat).await?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// The report takes the place of the screen, with what strikes again.
async fn attack(seat: &Seat<'_>) -> Result<(), Failed> {
    if !seat.call.has_begun() {
        seat.call.update_later().await?;
    }
    let (embed, may_strike_again) = match seat.strike().await {
        Ok(report) => {
            let is_standing = report.team.remaining_health > 0;
            let may_strike_again = report.assaults_left > 0 && is_standing;
            (report::embed(seat, &report), may_strike_again)
        }
        Err(why) => (failure(seat, why).await, false),
    };
    let row = screen::row(seat, may_strike_again, screen::to_raid(seat));
    seat.show(View::of_embeds(vec![embed]).with_rows([row]))
        .await
}

/// Why there was no assault.
async fn failure(seat: &Seat<'_>, why: Stopped) -> Embed {
    let told = match why {
        Stopped::Refused(refusal) => seat.said_with(refusal.text, &refusal.values()),
        Stopped::Database(error) => {
            tracing::error!(%error, guild_id = seat.guild_id(), "assaut de raid impossible");
            seat.said("rpg_raid_panel_attack_failed")
        }
    };
    let title = seat.said("rpg_raid_panel_attack_error");
    embeds::failure(seat.call.lang, &title, told).await
}
