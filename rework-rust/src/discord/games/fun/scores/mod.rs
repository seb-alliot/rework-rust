//! The points of each member at the games, and what a game won brings.
// Bot: funScoreService.ts.
pub mod counting;

use runique::{
    chrono::Utc,
    prelude::*,
    sea_orm::sea_query::{ExprTrait, OnConflict},
    translation::Lang,
};

use crate::channels::{Played, zone_on};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_writing::format::day_key;
use discord_shared::language::{said, said_with};
use entities_community_life::fun_game_player::{ActiveModel, Column, Entity};
use guild_fun::{REWARDS_PER_DAY, ServerGames};
use guild_progression::{
    coins, game_settings, is_running,
    member_gains::{self, Gains},
};

/// Those with a ranking, besides the counting which has its own.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Game {
    WordChain,
    GuessNumber,
    EmojiRiddle,
    NeverSay,
}

impl Game {
    /// As the database and the command name it.
    pub const fn key(self) -> &'static str {
        match self {
            Self::WordChain => "word_chain",
            Self::GuessNumber => "guess_number",
            Self::EmojiRiddle => "emoji_riddle",
            Self::NeverSay => "never_say",
        }
    }

    pub fn title(self, lang: Lang) -> String {
        said(lang, &format!("fun_game_{}", self.key()))
    }

    pub fn told_score(self, score: i32, lang: Lang) -> String {
        let text = match self {
            Self::WordChain => "fun_score_words",
            Self::GuessNumber | Self::EmojiRiddle => "fun_score_wins",
            Self::NeverSay => "fun_score_traps",
        };
        said_with(lang, text, &[("count", &score.to_string())])
    }
}

/// Gives a point to the member; tells how many they have.
pub async fn count_point(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    game: Game,
) -> Result<i32, DbErr> {
    let player = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        game: Set(game.key().to_string()),
        score: Set(1),
        rewarded_today: Set(0),
        ..Default::default()
    };
    let score = Expr::col((Entity, Column::Score));
    let player = Entity::insert(player)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::UserId, Column::Game])
                .value(Column::Score, score.add(1))
                .to_owned(),
        )
        .exec_with_returning(db)
        .await?;
    Ok(player.score)
}

/// Counts the win and gives what the server chose; the line to add to what is told, empty
/// without gains. A failure is only logged: who won must have their answer.
pub async fn reward_win(
    played: &Played<'_>,
    games: &ServerGames,
    game: Game,
    lang: Lang,
) -> String {
    let gains = match given_for(played, games, game).await {
        Ok(gains) => gains,
        Err(error) => {
            let (guild_id, game) = (played.guild_id, game.key());
            tracing::error!(%error, guild_id, game, "gain du jeu non versé");
            return String::new();
        }
    };
    if gains.is_empty() {
        return String::new();
    }
    let line = said_with(lang, "fun_reward_line", &[("gains", &gains.join(" · "))]);
    format!("\n{line}")
}

async fn given_for(
    played: &Played<'_>,
    games: &ServerGames,
    game: Game,
) -> Result<Vec<String>, DbErr> {
    let (db, guild_id, user_id) = (played.db(), played.guild_id, played.user_id.as_str());
    count_point(db, guild_id, user_id, game).await?;
    let mut asked = Gains::default();
    if games.fun_reward_coins > 0 && is_running(db, guild_id, "economy").await? {
        asked.coins = games.fun_reward_coins.into();
    }
    if games.fun_reward_xp > 0 && is_running(db, guild_id, "leveling").await? {
        asked.xp = games.fun_reward_xp.into();
    }
    if asked.coins == 0 && asked.xp == 0 || !claim_reward(db, guild_id, user_id, game).await? {
        return Ok(Vec::new());
    }

    let channel_id = Some(played.channel_id.as_str());
    let given = member_gains::give(played.engine, guild_id, user_id, asked, channel_id).await;
    let mut gains = Vec::new();
    if given.coins > 0 {
        let data_id = coins::server_of(db, guild_id).await;
        let settings = game_settings::of_server(db, &data_id).await?;
        gains.push(format!("+{} {}", given.coins, settings.currency_emoji));
    }
    if given.xp > 0 {
        gains.push(format!("+{} XP", given.xp));
    }
    Ok(gains)
}

/// Takes one of the rewards of the day; `false` when there is none left. Of two wins at
/// once, only one takes the last.
async fn claim_reward(db: &ADb, guild_id: &str, user_id: &str, game: Game) -> Result<bool, DbErr> {
    let zone = zone_on(db, guild_id).await?;
    let today = day_key(Utc::now().with_timezone(&zone).date_naive());
    let of_player = || {
        Entity::update_many()
            .filter(Column::GuildId.eq(guild_id))
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Game.eq(game.key()))
    };
    let is_another_day = Column::RewardedDay
        .is_null()
        .or(Column::RewardedDay.ne(today.as_str()));
    let first = of_player()
        .set(ActiveModel {
            rewarded_day: Set(Some(today.clone())),
            rewarded_today: Set(1),
            ..Default::default()
        })
        .filter(is_another_day)
        .exec(db)
        .await?;
    if first.rows_affected > 0 {
        return Ok(true);
    }
    let another = of_player()
        .col_expr(
            Column::RewardedToday,
            Expr::col(Column::RewardedToday).add(1),
        )
        .filter(Column::RewardedDay.eq(today))
        .filter(Column::RewardedToday.lt(REWARDS_PER_DAY))
        .exec(db)
        .await?;
    Ok(another.rows_affected > 0)
}

/// Tells the automations who won, and what the answer was.
pub fn tell_win(played: &Played<'_>, game: Game, answer: String) {
    let won = BusinessEvent::FunGameWon {
        game: game.key(),
        user_id: played.user_id.clone(),
        channel_id: played.channel_id.clone(),
        message_id: played.message_id.clone(),
        content: played.message.content.clone(),
        answer,
    };
    announce(played.guild_id, &won);
}
