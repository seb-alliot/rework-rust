//! The members guess what a few emojis stand for. A wrong answer costs nothing.
use runique::{prelude::*, tokio::sync::OwnedMutexGuard};

use super::{played::Played, words::comparable};
use crate::scores::{Game, reward_win, tell_win};
use base_discord::requests::messages::Message;
use base_locks::turns::wait_for_turn;
use discord_shared::{checks::failures::Failed, language::said_with};
use guild_fun::{
    ServerGames,
    emoji_riddles::riddle_under_way::{announce, buttons, change_riddle},
};

/// Of an answer and of the button that skips the riddle, the second sees what the first did.
pub async fn turn_of(guild_id: &str) -> OwnedMutexGuard<()> {
    wait_for_turn(format!("fun-riddle:{guild_id}")).await
}

/// The answers accepted, as they are kept; none when they can't be read.
pub fn answers_of(kept: Option<&str>) -> Vec<String> {
    kept.and_then(|kept| serde_json::from_str(kept).ok())
        .unwrap_or_default()
}

pub async fn play(played: &Played<'_>, games: &ServerGames) -> Result<(), Failed> {
    let text = played.text();
    if text.is_empty() {
        return Ok(());
    }
    let (db, guild_id) = (played.db(), played.guild_id);
    let _turn = turn_of(guild_id).await;
    let before = guild_fun::games(db, guild_id).await?;
    let uses_given = games.fun_emoji_riddle_use_defaults;
    let clue = before.emoji_riddle_emojis.as_deref().unwrap_or_default();
    let kept = before.emoji_riddle_answer.as_deref();
    if clue.is_empty() || kept.is_none_or(str::is_empty) {
        let lang = played.lang().await;
        let first = change_riddle(db, &before, uses_given, lang).await?;
        if let Some(emojis) = &first.emoji_riddle_emojis {
            announce(guild_id, &played.channel_id, emojis, lang).await;
        }
        return Ok(());
    }

    let mut answers = answers_of(kept).into_iter();
    let Some(shown) = answers.next() else {
        return Ok(());
    };
    let guess = comparable(text);
    if comparable(&shown) != guess && !answers.any(|answer| comparable(&answer) == guess) {
        return Ok(());
    }
    let lang = played.lang().await;
    let next = change_riddle(db, &before, uses_given, lang).await?;
    played.react("🎉").await;
    let gains = reward_win(played, games, Game::EmojiRiddle, lang).await;
    let values = [
        ("user", played.user.as_str()),
        ("clue", clue),
        ("answer", &shown),
        (
            "next",
            next.emoji_riddle_emojis.as_deref().unwrap_or_default(),
        ),
    ];
    let won = said_with(lang, "y1_fun_riddle_won", &values);
    let message = Message::text(format!("{won}{gains}")).with_components(vec![buttons(lang)]);
    played.reply(message).await;
    tell_win(played, Game::EmojiRiddle, shown);
    Ok(())
}
