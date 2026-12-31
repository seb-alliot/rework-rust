//! What a choice does to the player, and the end of the journey.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;
use sea_query::ExprTrait;

use super::{Roaming, Traveller};
use crate::fights::kinds::Armed;
use entities_games::rpg_profile::Column;
use guild_economy::adventure::adventure_events::{ShownChoice, choices};
use guild_progression::{
    characters,
    players::{Character, Playing, rewards::Rewarded},
    purses::Purse,
    refusals::{Refusal, Stopped},
};
use guild_rpg::chance::{SeededRng, js_numbers::floor_i32};

/// How much more a critical outcome does.
const CRITICAL: f64 = 1.5;
/// Under it, a wound is worse; as far from the top, a gain is better.
const CRITICAL_CHANCE: f64 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Luck {
    Usual,
    Failure,
    Success,
}

pub struct Outcome {
    pub event_emoji: String,
    pub event_title: String,
    pub choice: String,
    pub luck: Luck,
    pub health: i32,
    /// What the player really won or lost.
    pub coins: i32,
    pub xp: i32,
    pub title: Option<String>,
    /// The level reached.
    pub level: Option<i32>,
}

/// What a choice changes, luck included.
struct Effects {
    health: i32,
    coins: i32,
    xp: i32,
    luck: Luck,
}

/// Ends the journey of the player with the choice at `rank` of the event `event_id`.
pub async fn choose(player: &impl Playing, event_id: &str, rank: i32) -> Result<Outcome, Stopped> {
    player.may_roam()?;
    let refused = |text: &'static str| Stopped::from(Refusal::of(text, &[]));
    let traveller = player.player().await?;
    if !traveller.is_traveling {
        return Err(refused("rpg_err_travel_none"));
    }
    // The button of an older message would otherwise end a journey that just began.
    if let Some(minutes) = traveller.minutes_left() {
        let minutes = [("minutes", minutes)];
        return Err(Refusal::counting("rpg_err_travel_unfinished", &minutes).into());
    }
    let db = player.db();
    let event = traveller.event(db).await?;
    let event = event.filter(|event| event.id == event_id);
    let event = event.ok_or_else(|| refused("rpg_err_travel_event_mismatch"))?;
    let known = choices(&event.choices);
    let choice = usize::try_from(rank).ok().and_then(|rank| known.get(rank));
    let choice = choice.ok_or_else(|| refused("rpg_err_choice_invalid"))?;
    let level = i64::from(traveller.level);
    if level < choice.min_level {
        let levels = [("level", choice.min_level), ("current", level)];
        return Err(Refusal::counting("rpg_err_choice_level", &levels).into());
    }

    let effects = effects_of(choice, SeededRng::unguessable().draw());
    let most_health = floor_i32(player.armed(&traveller).await?.statistics.max_health);

    // Bot: the health was written from what had been read, and took back a potion drunk
    // meanwhile. The character is held, and each amount is what they really have.
    let transaction = db.begin().await?;
    let held = traveller.hold(&transaction).await?;
    if !held.is_traveling || held.travel_started_at != traveller.travel_started_at {
        return Err(refused("rpg_err_adventure_resolved"));
    }
    let health = held.health.saturating_add(effects.health);
    let health = Ord::max(0, Ord::min(most_health, health));
    let coins = Ord::max(-Ord::max(0, held.balance), effects.coins);
    let xp = Ord::max(-Ord::max(0, held.xp), effects.xp);
    held.back_home()
        .col_expr(Column::LastEventAt, Expr::value(None::<NaiveDateTime>))
        .col_expr(Column::Health, Expr::value(health))
        .col_expr(Column::Balance, Expr::col(Column::Balance).add(coins))
        .col_expr(Column::Xp, Expr::col(Column::Xp).add(xp))
        .exec(&transaction)
        .await?;
    let climbed = characters::climb(&transaction, player.data_id(), player.user_id()).await?;
    transaction.commit().await?;
    player.count_coins(i64::from(Ord::max(0, coins))).await;

    let title = player.win_title(choice.title_id).await;
    let title = title.unwrap_or_else(|error| {
        let (guild_id, user_id) = (player.guild_id(), player.user_id());
        tracing::warn!(%error, guild_id, user_id, "titre d'aventure non attribué");
        None
    });
    Ok(Outcome {
        choice: choice.text.to_string(),
        luck: effects.luck,
        health: effects.health,
        coins,
        xp,
        title: title.map(|title| title.name),
        level: climbed,
        event_emoji: event.emoji,
        event_title: event.title,
    })
}

/// `roll` between 0 and 1.
fn effects_of(choice: &ShownChoice<'_>, roll: f64) -> Effects {
    let whole = |effect: i64| i32::try_from(effect).unwrap_or(0);
    let more = |effect: i32| floor_i32(f64::from(effect) * CRITICAL);
    let usual = Effects {
        health: whole(choice.hp_effect),
        coins: whole(choice.coin_effect),
        xp: whole(choice.xp_effect),
        luck: Luck::Usual,
    };
    if roll < CRITICAL_CHANCE && usual.health < 0 {
        Effects {
            health: more(usual.health),
            luck: Luck::Failure,
            ..usual
        }
    } else if roll > 1.0 - CRITICAL_CHANCE && (usual.coins > 0 || usual.xp > 0) {
        Effects {
            coins: more(usual.coins),
            xp: more(usual.xp),
            luck: Luck::Success,
            ..usual
        }
    } else {
        usual
    }
}
