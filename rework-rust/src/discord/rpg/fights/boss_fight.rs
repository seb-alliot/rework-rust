//! A fight against a boss, played in one go (`runBossFight` of `rpgPanelService.ts`).
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::*;

use super::{
    DEFEAT, FightTexts, VICTORY,
    report::Reported,
    start::{Refusals, Starts},
};
use base_database::db::now;
use base_discord::requests::messages::Embed;
use discord_game_screens::{Seat, View};
use discord_shared::failures::Failed;
use entities_games::rpg_monster::Model as Monster;
use guild_adventures::fights::{
    creatures::{Prey, Wilds},
    kinds::BossFight,
    outcome::{Battle, Spoils},
    tolls::Toll,
};
use guild_progression::players::Playing;

const REFUSALS: Refusals = Refusals {
    waiting: ("rpg_boss_cooldown_title", "rpg_boss_cooldown_desc"),
    tired: ("rpg_boss_low_energy_title", "rpg_boss_low_energy_desc"),
    weak: ("rpg_boss_low_hp_title", "rpg_boss_low_hp_desc"),
};
const SHOWN_BLOWS: usize = 8;
const HOUR_MS: i64 = 3_600_000;
const MINUTE_MS: i64 = 60_000;

/// Who is fighting a boss right now. Without a wait between two bosses, two clicks at once
/// would both find the boss there, its rest only being known once the first fight is written.
static FIGHTING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

fn fighting() -> MutexGuard<'static, HashSet<String>> {
    FIGHTING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Holds the place of a player until their fight is over, whatever its end.
struct Place(String);

impl Place {
    fn taken_by(seat: &Seat<'_>) -> Option<Self> {
        let name = format!("{}:{}", seat.data_id(), seat.user_id());
        let is_free = fighting().insert(name.clone());
        // Made only then: dropped, it would free the place of the fight under way.
        is_free.then(|| Self(name))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        fighting().remove(&self.0);
    }
}

pub(super) async fn fight(seat: &Seat<'_>, boss_id: &str) -> Result<(), Failed> {
    let Some(_place) = Place::taken_by(seat) else {
        return Ok(());
    };
    let boss = seat.creature(boss_id).await?;
    let Some(boss) = boss.filter(|boss| boss.is_boss) else {
        let told = seat.said_with("rpg_boss_not_found_desc", &[("name", boss_id)]);
        return seat.tell_error(told).await;
    };
    let player = seat.player().await?;
    let toll = Toll::of_boss(seat.settings());
    if seat.must_wait(&toll, &player, &REFUSALS).await? {
        return Ok(());
    }
    if player.level < boss.level {
        let (level, own) = (boss.level.to_string(), player.level.to_string());
        let told = ("rpg_boss_low_level_title", "rpg_boss_low_level_desc");
        return seat
            .warn(told, &[("level", &level), ("myLevel", &own)])
            .await;
    }
    if seat.is_unfit(&toll, &player, &REFUSALS).await? || is_resting(seat, &boss).await? {
        return Ok(());
    }
    if !seat.pays(&toll, &player, &REFUSALS).await? {
        return Ok(());
    }

    let fought = BossFight::play(seat, player.clone(), boss, toll.clone()).await;
    let written = match fought {
        Ok(fight) => settled(seat, &fight).await.map(|spoils| (fight, spoils)),
        Err(error) => Err(error),
    };
    let (fight, spoils) = match written {
        Ok(written) => written,
        Err(error) => {
            seat.give_back(&toll, &player).await;
            return Err(error.into());
        }
    };
    show(seat, &fight, &spoils).await
}

async fn settled(seat: &Seat<'_>, fight: &BossFight) -> Result<Spoils, DbErr> {
    if fight.is_won {
        fight.won(seat).await
    } else {
        fight.lost(seat).await
    }
}

/// Whether the boss still licks the wounds this player gave it; they are told until when.
async fn is_resting(seat: &Seat<'_>, boss: &Monster) -> Result<bool, Failed> {
    let beaten = seat.victories_over(vec![boss.id.as_str()]).await?;
    let beaten = beaten.get(&boss.id);
    let Some(back) = beaten.and_then(|beaten| boss.rests_until(beaten.last)) else {
        return Ok(false);
    };
    let left = Ord::max(0, (back - now()).num_milliseconds());
    let hours = (left / HOUR_MS).to_string();
    let minutes = ((left % HOUR_MS + MINUTE_MS - 1) / MINUTE_MS).to_string();
    let values = [
        ("name", boss.name.as_str()),
        ("hours", hours.as_str()),
        ("minutes", minutes.as_str()),
    ];
    let told = ("rpg_boss_respawn_title", "rpg_boss_respawn_desc");
    seat.warn(told, &values).await?;
    Ok(true)
}

async fn show(seat: &Seat<'_>, fight: &BossFight, spoils: &Spoils) -> Result<(), Failed> {
    let boss = fight.creature();
    let blows = seat.last_blows(&fight.blows, &boss.signed(), SHOWN_BLOWS);
    let (title, color) = if fight.is_won {
        ("rpg_boss_won_title", VICTORY)
    } else {
        ("rpg_boss_lost_title", DEFEAT)
    };
    let currency = seat.settings().currency_emoji.as_str();
    let mut embed = Embed {
        title: format!("{} - {}", seat.said(title), boss.signed()),
        description: Some(format!("{}\n\n{blows}", boss.description)),
        color,
        fields: fight.figures(seat, spoils, Some(currency)),
        ..Embed::default()
    };
    let sale = if fight.is_won {
        fight.celebrate(seat, spoils, &mut embed).await
    } else {
        embed.fields.extend(seat.level_reached(spoils.level));
        None
    };
    let rows = sale.into_iter().chain([seat.back_row(true)]);
    seat.show(View::of_embeds(vec![embed]).with_rows(rows))
        .await
}
