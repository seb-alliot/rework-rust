//! The members look for a number between 1 and 1000.
use std::cmp::Ordering;

use runique::prelude::*;

use super::played::Played;
use crate::scores::{Game, reward_win, tell_win};
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, language::said_with};
use entities_community_life::fun_game_state::{ActiveModel, Column, Entity};
use guild_fun::{ServerGames, number_to_guess};

pub async fn play(played: &Played<'_>, games: &ServerGames) -> Result<(), Failed> {
    let text = played.text();
    if text.is_empty() || !text.bytes().all(|digit| digit.is_ascii_digit()) {
        return Ok(());
    }
    let (db, guild_id) = (played.db(), played.guild_id);
    let target = guild_fun::games(db, guild_id).await?.guess_number_target;
    // One too long to be read is above any number to guess.
    let guess = text.parse().unwrap_or(i32::MAX);
    match guess.cmp(&target) {
        Ordering::Less => played.react("⬆️").await,
        Ordering::Greater => played.react("⬇️").await,
        Ordering::Equal => {
            Entity::update_many()
                .set(ActiveModel {
                    guess_number_target: Set(number_to_guess()),
                    ..Default::default()
                })
                .filter(Column::GuildId.eq(guild_id))
                .exec(db)
                .await?;
            played.react("🎉").await;
            let lang = played.lang().await;
            let gains = reward_win(played, games, Game::GuessNumber, lang).await;
            let target = target.to_string();
            let values = [("user", played.user.as_str()), ("target", &target)];
            let won = said_with(lang, "y1_fun_guess_won", &values);
            played.reply(Message::text(format!("{won}{gains}"))).await;
            tell_win(played, Game::GuessNumber, target);
        }
    }
    Ok(())
}
