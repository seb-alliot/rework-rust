//! A duel, played in one go and written at once: the energy, the wait, both ratings and the
//! reward, all of them or none.
use runique::{
    prelude::*,
    sea_orm::{ActiveValue::Unchanged, DatabaseTransaction, TransactionTrait},
};
use sea_query::ExprTrait;

use super::{
    Contending, ENERGY_COST, Hindrance, LEAST_LEVEL,
    ratings::{exchanged, moved, next_streak, reward},
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use entities_games::{
    rpg_arena_match::ActiveModel as Journal,
    rpg_arena_record::{ActiveModel, Entity, Model as Record},
    rpg_profile::{Column as Player, Entity as Players, Model as Character},
};
use guild_progression::{
    characters,
    players::Playing,
    purses::Purse,
    refusals::{Refusal, Stopped},
    worth::{Belongings, Fighter},
};
use guild_rpg::{
    chance::SeededRng,
    fighters::{
        combatant::Fights,
        duel::{Duel, Side},
    },
};

/// A player who asked for a duel, and the one they chose.
struct Pairing {
    challenger: Fighter,
    opponent: Fighter,
}

impl Duel for Pairing {
    const RESTS_EVERY_TURN: bool = true;

    fn first(&self) -> &dyn Fights {
        &self.challenger
    }

    fn second(&self) -> &dyn Fights {
        &self.opponent
    }
}

/// A blow of a duel, as it is told.
#[derive(Clone, Copy, Debug)]
pub struct Exchange {
    /// Of who asked for the duel.
    pub is_own: bool,
    pub damage: f64,
    pub is_critical: bool,
    pub skill_name: Option<&'static str>,
}

/// The health a side is left with, and all it had.
#[derive(Clone, Copy, Debug)]
pub struct Left {
    pub health: f64,
    pub most: f64,
}

struct Fought {
    is_won: bool,
    exchanges: Vec<Exchange>,
    own: Left,
    other: Left,
}

pub struct Report {
    pub is_won: bool,
    pub exchanges: Vec<Exchange>,
    pub own: Left,
    pub other: Left,
    /// The points that went from one to the other.
    pub points: i32,
    pub rating: i32,
    pub streak: i32,
    pub coins: i64,
    pub xp: i64,
    /// The level they reached.
    pub level: Option<i32>,
}

/// Fights `opponent_id`.
pub async fn fight(player: &impl Playing, opponent_id: &str) -> Result<Report, Stopped> {
    let user_id = player.user_id();
    if opponent_id == user_id {
        return Err(Refusal::of("rpg_err_arena_self", &[]).into());
    }
    player.arena_opened()?;
    let (db, data_id) = (player.db(), player.data_id());
    let challenger = player.player().await?;
    let opponent = search!(Players => GuildId eq data_id, UserId eq opponent_id);
    let Some(opponent) = opponent.first(db).await? else {
        return Err(Refusal::of("rpg_err_arena_opponent_no_profile", &[]).into());
    };
    let least_level = [("level", i64::from(player.rule(LEAST_LEVEL)))];
    if opponent.level < player.rule(LEAST_LEVEL) {
        return Err(Refusal::counting("rpg_err_arena_opponent_level", &least_level).into());
    }
    player.enlist(&[user_id, opponent_id]).await?;
    let own = search!(Entity => GuildId eq data_id, UserId eq user_id);
    let last = own.first(db).await?.and_then(|own| own.last_match_at);
    match player.hindrance(&challenger, last) {
        None => {}
        Some(Hindrance::Level) => {
            return Err(Refusal::counting("rpg_err_arena_level", &least_level).into());
        }
        Some(Hindrance::Energy) => return Err(player.too_tired().into()),
        Some(Hindrance::Waiting(seconds)) => {
            let left = [("seconds", seconds)];
            return Err(Refusal::counting("rpg_err_arena_cooldown", &left).into());
        }
    }

    let fought = played(player, [challenger, opponent]).await?;
    let written = write(player, opponent_id, fought).await?;
    player.count_coins(written.coins).await;
    let (guild_id, is_won, points) = (player.guild_id(), written.is_won, written.points);
    tracing::info!(
        guild_id,
        user_id,
        opponent_id,
        is_won,
        points,
        "duel d'arène"
    );
    let duel = BusinessEvent::RpgArenaDuel {
        user_id: user_id.to_string(),
        opponent_id: opponent_id.to_string(),
        victory: is_won,
        rating: written.rating.into(),
        streak: written.streak.into(),
    };
    announce(guild_id, &duel);
    Ok(written)
}

async fn played(player: &impl Playing, fighters: [Character; 2]) -> Result<Fought, DbErr> {
    let belongings = Belongings::of(player.db(), player.settings(), &fighters).await?;
    let [challenger, opponent] = &fighters;
    let pairing = Pairing {
        challenger: belongings.fighter_of(challenger),
        opponent: belongings.fighter_of(opponent),
    };
    let end = pairing.run(&mut SeededRng::unguessable());
    let left = |fighter: &Fighter, health: f64| Left {
        health,
        most: fighter.statistics.max_health,
    };
    let own = left(&pairing.challenger, end.first_health);
    let other = left(&pairing.opponent, end.second_health);
    // Out of turns, the one with the greater share of their health wins, and on a tie the one
    // who was challenged: else the same duel could be asked for again and again.
    let is_won = if own.health > 0.0 && other.health > 0.0 {
        own.health / own.most > other.health / other.most
    } else {
        own.health > 0.0
    };
    let exchanges = end.turns.iter().map(|turn| Exchange {
        is_own: turn.side == Side::First,
        damage: turn.damage,
        is_critical: turn.is_critical,
        skill_name: turn.skill.map(|skill| skill.name),
    });
    Ok(Fought {
        is_won,
        exchanges: exchanges.collect(),
        own,
        other,
    })
}

// Bot: `fightArenaDuel` took the energy and the wait before reading the pieces of both: when
// that or what followed failed, they were lost without a duel.
async fn write(
    player: &impl Playing,
    opponent_id: &str,
    fought: Fought,
) -> Result<Report, Stopped> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    let transaction = player.db().begin().await?;
    let (own, other) = held(player, &transaction, opponent_id).await?;
    // Another duel ended since the wait was first looked at.
    if player.left_since(own.last_match_at).is_some() {
        return Err(Refusal::of("rpg_err_arena_busy", &[]).into());
    }
    let cost = player.rule(ENERGY_COST);
    let spent = Players::update_many()
        .col_expr(Player::Energy, Expr::col(Player::Energy).sub(cost))
        .filter(Player::GuildId.eq(data_id))
        .filter(Player::UserId.eq(user_id))
        .filter(Player::Energy.gte(cost))
        .exec(&transaction)
        .await?;
    if spent.rows_affected == 0 {
        return Err(player.too_tired().into());
    }

    let is_won = fought.is_won;
    let points = if is_won {
        exchanged(own.rating, other.rating)
    } else {
        exchanged(other.rating, own.rating)
    };
    let own = ActiveModel {
        last_match_at: Set(Some(now())),
        ..own.after(points, is_won)
    };
    let own = own.update(&transaction).await?;
    let other = other.after(points, !is_won).update(&transaction).await?;
    let (coins, xp) = reward(points, is_won);
    let winner_id = if is_won { user_id } else { opponent_id };
    let journal = Journal {
        guild_id: Set(data_id.to_string()),
        challenger_id: Set(user_id.to_string()),
        opponent_id: Set(opponent_id.to_string()),
        winner_id: Set(winner_id.to_string()),
        rating_change: Set(points),
        challenger_rating_after: Set(own.rating),
        opponent_rating_after: Set(other.rating),
        // Within the points of a duel.
        coins_awarded: Set(coins as i32),
        ..Default::default()
    };
    journal.insert(&transaction).await?;
    // Bot: the experience of a duel never climbed a level before the next gain.
    let level = characters::earn(&transaction, data_id, user_id, coins, xp).await?;
    transaction.commit().await?;
    Ok(Report {
        is_won,
        exchanges: fought.exchanges,
        own: fought.own,
        other: fought.other,
        points,
        rating: own.rating,
        streak: own.streak,
        coins,
        xp,
        level,
    })
}

/// Both lines of the ladder, held until the end: their own, then that of the opponent. Taken
/// in one order whoever asks, for two duels never to wait for each other.
async fn held(
    player: &impl Playing,
    transaction: &DatabaseTransaction,
    opponent_id: &str,
) -> Result<(Record, Record), Stopped> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    let both = search!(Entity =>
        GuildId eq data_id, UserId in [user_id, opponent_id], asc Id)
    .into_select()
    .lock_exclusive()
    .all(transaction)
    .await?;
    let (mut own, other): (Vec<Record>, Vec<Record>) = both
        .into_iter()
        .partition(|record| record.user_id == user_id);
    match (own.pop(), other.into_iter().next()) {
        (Some(own), Some(other)) => Ok((own, other)),
        _ => Err(Refusal::of("rpg_err_arena_ranking_missing", &[]).into()),
    }
}

trait Rated {
    /// The line once a duel moved `points`.
    fn after(&self, points: i32, is_won: bool) -> ActiveModel;
}

impl Rated for Record {
    fn after(&self, points: i32, is_won: bool) -> ActiveModel {
        let rating = moved(self.rating, points, is_won);
        ActiveModel {
            id: Unchanged(self.id.clone()),
            rating: Set(rating),
            best_rating: Set(Ord::max(self.best_rating, rating)),
            wins: Set(self.wins + i32::from(is_won)),
            losses: Set(self.losses + i32::from(!is_won)),
            streak: Set(next_streak(self.streak, is_won)),
            ..<ActiveModel as Default>::default()
        }
    }
}
