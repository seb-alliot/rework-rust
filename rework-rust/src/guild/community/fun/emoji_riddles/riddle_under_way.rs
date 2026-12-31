//! The riddle members are guessing: the next one, and the message that shows it.
//! Its emojis stand only in the database: that message is all the players see of it.
use runique::{prelude::*, translation::Lang};

use super::{given_riddles::given, riddle_storage::of_server};
use crate::one_below;
use base_database::db::now;
use base_discord::{
    requests::messages::{
        self, Message,
        components::{Button, Component, Style},
    },
    server_content::channels,
};
use entities_community_life::fun_game_state::{ActiveModel, Model};

/// The buttons of a riddle.
pub const HINT: &str = "funriddle:hint";
pub const SKIP: &str = "funriddle:skip";

/// Puts another riddle under way than the one of `games`: one of the staff, or of those
/// the bot brings when the server keeps them or has none of its own.
pub async fn change_riddle<C: ConnectionTrait>(
    db: &C,
    games: &Model,
    uses_given: bool,
    lang: Lang,
) -> Result<Model, DbErr> {
    let own = of_server(db, &games.guild_id).await?;
    let mut riddles: Vec<(String, Vec<String>)> = own
        .into_iter()
        .filter(|riddle| !riddle.answers.is_empty())
        .map(|riddle| (riddle.emojis, riddle.answers))
        .collect();
    if uses_given || riddles.is_empty() {
        riddles.extend(given(lang).map(|(emojis, answers)| {
            let answers = answers.into_iter().map(String::from);
            (String::from(emojis), answers.collect())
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
        emoji_riddle_started_at: Set(Some(now())),
        ..Default::default()
    }
    .update(db)
    .await
}

/// Those under a riddle. They act on the one under way, even below a former one.
pub fn buttons(lang: Lang) -> Component {
    let button =
        |id: &str, label: &str| Button::new(Style::Secondary, id, lang.get(label).to_string());
    Component::buttons(vec![
        button(HINT, "bot.fun_riddle_btn_hint"),
        button(SKIP, "bot.fun_riddle_btn_skip"),
    ])
}

/// Shows the riddle in `channel_id`. The change is written by then: a failure is only
/// logged, as in the bot.
pub async fn announce(guild_id: &str, channel_id: &str, emojis: &str, lang: Lang) {
    let channel = match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(channel)) => channel,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon du rébus illisible");
            return;
        }
    };
    let text = lang
        .get("bot.y1_fun_riddle_new")
        .replace("{emojis}", emojis);
    let message = Message::text(text).with_components(vec![buttons(lang)]);
    if let Err(error) = messages::post(&channel.id, &message).await {
        tracing::warn!(%error, guild_id, channel_id, "rébus non publié");
    }
}
