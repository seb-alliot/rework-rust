//! The fight of a floor, played in one go, and the end of the game when it was the last one
//! or a defeat.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;
use sea_query::ExprTrait;

use super::{
    Barred, Halted, WEAKNESS,
    clear::{FirstClear, open_chest},
    floors::Bosses,
    loot::Loot,
    runs::{ACTIVE, Climbed, Closing, Delving},
    settlement::{Outcome, Paid, Settlement, Settling},
};
use crate::fights::{
    creatures::{AutomaticFight, Foe},
    first_victory::FirstVictory,
    kinds::{Armed, Blow, Retold},
    outcome::Wound,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use entities_games::{
    rpg_dungeon::Model as Dungeon,
    rpg_dungeon_run::{ActiveModel, Column, Entity, Model as Row},
    rpg_monster::Model as Monster,
    rpg_profile::{Column as Player, Entity as Players, Model as Character},
};
use guild_core::language;
use guild_economy::creatures::loot::Lootable;
use guild_progression::{
    game_rules::DUNGEON_PATIENCE,
    players::{Character as _, Playing},
    purses::Purse,
};
use guild_rpg::{
    chance::{SeededRng, js_numbers::rounded_i32},
    fighters::duel::Duel,
};

/// What a floor adds to the loot that waits.
pub struct Gains {
    pub xp: i32,
    pub coins: i32,
    pub drop: Option<Loot>,
}

pub struct FloorFight {
    /// From zero.
    pub floor: i32,
    pub boss: Monster,
    pub blows: Vec<Blow>,
    /// `None` for a defeat.
    pub gains: Option<Gains>,
    /// Once the floor ended the game.
    pub settlement: Option<Settlement>,
}

/// A fight already played but not written yet.
struct Fought {
    blows: Vec<Blow>,
    wound: Wound,
    gains: Option<Gains>,
}

/// Fights the boss of `floor`, the one the button was drawn for: pressed twice, it fights
/// once. A dungeon closed meanwhile lets the games under way end: their energy was paid.
pub async fn fight(player: &impl Playing, run_id: &str, floor: i32) -> Result<FloorFight, Halted> {
    let db = player.db();
    let (run, dungeon) = player.own_run(db, run_id).await?.ok_or(Barred::Gone)?;
    if run.status != ACTIVE || run.floors_cleared != floor {
        return Err(Barred::Stale.into());
    }
    if player.is_idle(run.last_action_at) {
        db.close_run(run_id, Outcome::Defeated).await?;
        return Err(Barred::Expired(player.rule(DUNGEON_PATIENCE)).into());
    }
    let bosses = Bosses::of(player).await?;
    let floors = bosses.floors(run.floor_names());
    let total_floors = floors.len();
    let at = usize::try_from(floor).unwrap_or(total_floors);
    let boss = floors.get(at).and_then(|here| here.boss);
    let boss = boss.ok_or(Barred::Broken)?.clone();
    let character = player.player().await?;
    if character.health <= WEAKNESS {
        return Err(Barred::Weak.into());
    }

    let fought = played(player, &character, &boss).await?;
    let is_last = at + 1 >= total_floors;
    let outcome = match &fought.gains {
        None => Some(Outcome::Defeated),
        Some(_) if is_last => Some(Outcome::Completed),
        Some(_) => None,
    };
    let after = after(run, fought.gains.as_ref(), outcome);

    let transaction = db.begin().await?;
    character.hold(&transaction).await?;
    let written = Entity::update_many()
        .set(changes(&after))
        .filter(Column::Id.eq(run_id))
        .filter(Column::Status.eq(ACTIVE))
        .filter(Column::FloorsCleared.eq(floor))
        .exec(&transaction)
        .await?;
    if written.rows_affected == 0 {
        return Err(Barred::Stale.into());
    }
    let beaten = i32::from(fought.gains.is_some());
    Players::update_many()
        .col_expr(Player::Health, fought.wound.health())
        .col_expr(
            Player::TotalBossesKilled,
            Expr::col(Player::TotalBossesKilled).add(beaten),
        )
        .col_expr(Player::UpdatedAt, Expr::value(now()))
        .filter(Player::Id.eq(character.id.as_str()))
        .exec(&transaction)
        .await?;
    // A level heals, so what is paid comes after the wounds.
    let settlement = match outcome {
        None => None,
        Some(outcome) => {
            let paid = match outcome {
                Outcome::Defeated => Paid::default(),
                _ => {
                    player
                        .pay(&transaction, &character, &after, Some(&dungeon))
                        .await?
                }
            };
            let cleared = (after.floors_cleared, total_floors);
            Some(Settlement::of(outcome, dungeon, cleared, paid))
        }
    };
    transaction.commit().await?;

    let settlement = match settlement {
        Some(ended) if ended.outcome == Outcome::Completed => {
            Some(completed(player, &character, ended).await)
        }
        other => other,
    };
    Ok(FloorFight {
        floor,
        boss,
        blows: fought.blows,
        gains: fought.gains,
        settlement,
    })
}

async fn played(
    player: &impl Playing,
    character: &Character,
    boss: &Monster,
) -> Result<Fought, DbErr> {
    let fighter = player.armed(character).await?;
    let most = fighter.statistics.max_health;
    let fight = AutomaticFight {
        fighter: &fighter,
        foe: Foe::of(boss),
        health: f64::from(character.health).min(most),
    };
    let mut luck = SeededRng::unguessable();
    let end = fight.run(&mut luck);
    let whole = |amount: i64| i32::try_from(amount).unwrap_or(i32::MAX);
    let gains = (end.second_health <= 0.0).then(|| {
        let loot = boss.loot(&mut luck);
        Gains {
            xp: whole(loot.xp),
            coins: whole(loot.coins),
            drop: loot.drop.map(|drop| Loot {
                item_name: drop.item_name,
                emoji: Some(drop.emoji).filter(|emoji| !emoji.is_empty()),
            }),
        }
    });
    Ok(Fought {
        blows: end.blows(),
        wound: Wound::By {
            change: rounded_i32(end.first_health - fight.health),
            most: rounded_i32(most),
        },
        gains,
    })
}

/// The game as the floor leaves it. Whoever read it at the same floor read the same figures:
/// they only change when a floor falls.
fn after(mut run: Row, gains: Option<&Gains>, outcome: Option<Outcome>) -> Row {
    if let Some(gains) = gains {
        run.floors_cleared += 1;
        run.xp_earned = run.xp_earned.saturating_add(gains.xp);
        run.coins_earned = run.coins_earned.saturating_add(gains.coins);
        run.last_action_at = now();
        if let Some(drop) = &gains.drop {
            let mut held = Loot::all_in(&run.loot);
            held.push(drop.clone());
            run.loot = held.iter().map(Loot::as_stored).collect();
        }
    }
    if let Some(outcome) = outcome {
        run.status = outcome.written().to_string();
        run.ended_at = Some(now());
    }
    run
}

fn changes(run: &Row) -> ActiveModel {
    ActiveModel {
        status: Set(run.status.clone()),
        floors_cleared: Set(run.floors_cleared),
        xp_earned: Set(run.xp_earned),
        coins_earned: Set(run.coins_earned),
        loot: Set(run.loot.clone()),
        last_action_at: Set(run.last_action_at),
        ended_at: Set(run.ended_at),
        ..Default::default()
    }
}

/// All that follows a dungeon finished and paid, down to the automations of the server. What
/// fails is only logged: the report still comes.
async fn completed(player: &impl Playing, character: &Character, ended: Settlement) -> Settlement {
    let (guild_id, user_id) = (player.guild_id(), player.user_id());
    let dungeon: &Dungeon = &ended.dungeon;
    player.count_coins(ended.paid.coins).await;
    let lang = language::chosen(player.db(), guild_id).await;
    let chest = open_chest(player, character, dungeon, lang).await;
    let first = FirstClear { dungeon, lang }.win(player).await;
    let first = first.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, name = %dungeon.name, "premier vainqueur du donjon non enregistré");
        None
    });
    let (more_xp, more_coins) = first
        .as_ref()
        .map_or((0, 0), |prize| (prize.xp, prize.coins));
    let xp = ended.paid.xp + more_xp;
    let level = player.reached_level(character, xp).await;
    let cleared = BusinessEvent::RpgDungeonCleared {
        user_id: user_id.to_string(),
        dungeon_name: dungeon.name.clone(),
        floors: ended.floors_cleared.into(),
        xp,
        coins: ended.paid.coins + more_coins,
        first_clear: first.is_some(),
    };
    announce(guild_id, &cleared);
    Settlement {
        chest,
        first,
        level,
        ..ended
    }
}
