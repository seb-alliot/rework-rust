//! A fight the player leads, one button after the other (`startFightSession` of
//! `rpgPanelService.ts`): what it takes to start, then its turns.
mod drawing;
mod running;

use runique::prelude::*;

pub(super) use self::running::play;

use self::running::Fight;
use super::start::{Refusals, Starts};
use discord_game_screens::{Panel, Rpg, Seat, View};
use discord_shared::{
    checks::failures::Failed, screens::embeds, sending::calls::ComponentCall, turns::wait_for_turn,
};
use entities_games::{rpg_monster::Model as Monster, rpg_profile::Model as Player};
use guild_adventures::fights::{
    creatures::{Prey, Wilds},
    kinds::LedFight,
    tolls::Toll,
};
use guild_progression::players::Playing;

/// Before what the player does of their turn, in the names of the buttons.
pub(super) const PREFIX: &str = "combat_";

const REFUSALS: Refusals = Refusals {
    waiting: ("rpg_fight_cooldown_title", "rpg_fight_cooldown_desc"),
    tired: ("rpg_fight_low_energy_title", "rpg_fight_low_energy_desc"),
    weak: ("rpg_fight_low_hp_title", "rpg_fight_low_hp_desc"),
};

/// Starts a fight in the message whose button was pressed: against `tracked_id`, or against
/// a creature met by chance.
pub(super) async fn begin(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    tracked_id: Option<&str>,
) -> Result<(), Failed> {
    let Some(shown) = &pressed.message else {
        return Ok(());
    };
    let message_id = shown.id.to_string();
    if !seat.settings().rpg_enabled {
        let told = ("rpg_travel_disabled_title", "rpg_boss_disabled_desc");
        return seat.warn(told, &[]).await;
    }
    // One message shows one fight: of two clicks at once, the second finds the first one's.
    let _turn = wait_for_turn(format!("rpg-fight:{message_id}")).await;
    let player = seat.player().await?;
    // Known before anything is paid: a refusal costs nothing.
    let tracked = match tracked_id {
        Some(id) => match tracked(seat, &player, id).await? {
            Some(creature) => Some(creature),
            None => return Ok(()),
        },
        None => None,
    };
    let toll = if tracked.is_some() {
        Toll::of_hunt(seat.settings())
    } else {
        Toll::of_fight(seat.settings())
    };
    if seat.must_wait(&toll, &player, &REFUSALS).await?
        || seat.is_unfit(&toll, &player, &REFUSALS).await?
        || Fight::is_running_on(&message_id)
        || !seat.pays(&toll, &player, &REFUSALS).await?
    {
        return Ok(());
    }

    match against(seat, &player, tracked, &toll).await {
        Ok(Some(battle)) => Fight::open(seat, message_id, battle).await,
        Ok(None) => {
            seat.give_back(&toll, &player).await;
            let title = seat.said("rpg_fight_no_monster_title");
            let text = seat.said("rpg_fight_no_monster_desc");
            let why = embeds::failure(seat.call.lang, &title, text).await;
            let view = View::of_embeds(vec![why]).with_rows([Rpg::home_row(seat)]);
            seat.show(view).await
        }
        // Bot: rpgPanelService.ts gave the energy back when no creature was found, but not
        // when reading the player's pieces or skills failed.
        Err(error) => {
            seat.give_back(&toll, &player).await;
            Err(error.into())
        }
    }
}

/// The fight, `None` when the server has no creature to meet.
async fn against(
    seat: &Seat<'_>,
    player: &Player,
    tracked: Option<Monster>,
    toll: &Toll,
) -> Result<Option<LedFight>, DbErr> {
    let is_tracked = tracked.is_some();
    let creature = match tracked {
        Some(creature) => Some(creature),
        None => seat.encounter(player.level).await?,
    };
    let Some(creature) = creature else {
        return Ok(None);
    };
    let (player, toll) = (player.clone(), toll.clone());
    let battle = LedFight::begin(seat, player, creature, toll, is_tracked);
    battle.await.map(Some)
}

/// The creature a button hunts, `None` once the player is told why they can't. The button of
/// an old screen keeps its creature: only the one they track now is hunted.
async fn tracked(seat: &Seat<'_>, player: &Player, id: &str) -> Result<Option<Monster>, Failed> {
    let asked = seat.creature(id).await?;
    let known = player.tracked_monster_id.as_deref();
    let is_gone = asked.as_ref().is_none_or(|asked| asked.is_boss);
    let Some(asked) = asked.filter(|asked| asked.may_be_tracked_at(player.level)) else {
        // It will never be hunted again: kept, the hub would show a button for nothing.
        if is_gone && known == Some(id) {
            seat.track(None).await?;
        }
        let told = ("rpg_hunt_refused_title", "rpg_hunt_refused_desc");
        seat.warn(told, &[]).await?;
        return Ok(None);
    };
    // Compared once found: a shipped creature the server rewrote since has another
    // identifier, and the former one still names it.
    let current = match known {
        Some(known) => seat.creature(known).await?,
        None => None,
    };
    match current {
        None => {
            let told = ("rpg_hunt_no_track_title", "rpg_hunt_no_track_desc");
            seat.warn(told, &[]).await?;
            Ok(None)
        }
        Some(current) if current.id != asked.id => {
            let told = ("rpg_hunt_not_tracked_title", "rpg_hunt_not_tracked_desc");
            seat.warn(told, &[("name", &current.signed())]).await?;
            Ok(None)
        }
        Some(_) => Ok(Some(asked)),
    }
}
