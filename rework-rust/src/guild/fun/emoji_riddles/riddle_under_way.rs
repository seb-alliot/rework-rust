//! The riddle members are guessing: the next one, and the message that shows it.
//! Its emojis stand only in the database: that message is all the players see of it.
use runique::{prelude::*, utils::aliases::ADb};

use super::{GIVEN, riddle_storage::of_server};
use crate::one_below;
use base_discord::{
    requests::messages::{self, Message},
    server_content::channels,
};
use entities_community_life::fun_game_state::{ActiveModel, Model};
use guild_core::language::spoken_on;

/// Puts another riddle under way than the one of `games`: one of the staff, or of those
/// the bot brings when the server keeps them or has none of its own.
pub(crate) async fn change_riddle<C: ConnectionTrait>(
    db: &C,
    games: &Model,
    uses_given: bool,
) -> Result<Model, DbErr> {
    let own = of_server(db, &games.guild_id).await?;
    let mut riddles: Vec<(String, Vec<String>)> = own
        .into_iter()
        .filter(|riddle| !riddle.answers.is_empty())
        .map(|riddle| (riddle.emojis, riddle.answers))
        .collect();
    if uses_given || riddles.is_empty() {
        riddles.extend(GIVEN.iter().map(|(emojis, answers)| {
            let answers = answers.iter().map(|answer| String::from(*answer));
            (String::from(*emojis), answers.collect())
        }));
    }
    // The answer just given would serve again at once.
    let under_way = games.emoji_riddle_emojis.as_deref();
    if riddles
        .iter()
        .any(|(emojis, _)| Some(emojis.as_str()) != under_way)
    {
        riddles.retain(|(emojis, _)| Some(emojis.as_str()) != under_way);
    }
    let (emojis, answers) = riddles.swap_remove(one_below(riddles.len()));
    let answers = serde_json::to_string(&answers).map_err(|why| DbErr::Json(why.to_string()))?;
    ActiveModel {
        guild_id: Set(games.guild_id.clone()),
        emoji_riddle_emojis: Set(Some(emojis)),
        emoji_riddle_answer: Set(Some(answers)),
        ..Default::default()
    }
    .update(db)
    .await
}

/// Shows the riddle in `channel_id`. The change is written by then: a failure is only
/// logged, as in the bot.
pub(crate) async fn announce(db: &ADb, guild_id: &str, channel_id: &str, emojis: &str) {
    let channel = match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(channel)) => channel,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon du rébus illisible");
            return;
        }
    };
    let lang = spoken_on(db, guild_id).await;
    let text = lang
        .get("bot.y1_fun_riddle_new")
        .replace("{emojis}", emojis);
    if let Err(error) = messages::post(&channel.id, &Message::text(text)).await {
        tracing::warn!(%error, guild_id, channel_id, "rébus non publié");
    }
}
