//! `PATCH /fun`: the channels and the rules of the games. A riddle that starts, or
//! moves to another channel, is posted there.
use runique::prelude::serde_json::Value;
use runique::sea_orm::{ActiveValue, DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::*,
    translation::{Lang, t},
    utils::aliases::ADb,
};

use super::{
    ServerGames, answer, emoji_riddles::riddle_under_way, enter, games, note, number_to_guess,
};
use crate::formulaires::FunSettings;
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::is_truthy;
use entities_community_life::fun_game_state as state;
use entities_servers::guild as server_row;
use form_shared::why_refused;
use guild_core::{access::InGuild, language::spoken_on, network::data_server};

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

fn unknown_server() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.guild_not_found"))
}

/// The settings sent, the others left as they are. `funEnabled` isn't read:
/// the Modules page turns the games on and off.
fn changes_in(sent: &Value) -> Result<server_row::ActiveModel, Failure> {
    let channel = |name: &str| match sent.get(name) {
        None => Ok(NotSet),
        Some(Value::Null) => Ok(Set(None)),
        Some(Value::String(id)) => Ok(Set(Some(id.clone()))),
        Some(_) => Err(bad_request("api.payload_invalid")),
    };
    let punitive_mode = match sent.get("funPunitiveMode") {
        None => NotSet,
        Some(Value::Bool(is_on)) => Set(*is_on),
        Some(_) => return Err(bad_request("api.payload_invalid")),
    };
    // Anything but a number leaves the reward as it is.
    let reward = |name: &str| match sent.get(name).and_then(Value::as_f64) {
        None => NotSet,
        Some(reward) => Set(reward.round().clamp(0.0, FunSettings::MOST_REWARD.into()) as i32),
    };
    let use_defaults = sent.get("funEmojiRiddleUseDefaults");
    Ok(server_row::ActiveModel {
        fun_counting_channel_id: channel("funCountingChannelId")?,
        fun_one_word_story_channel_id: channel("funOneWordStoryChannelId")?,
        fun_guess_number_channel_id: channel("funGuessNumberChannelId")?,
        fun_word_chain_channel_id: channel("funWordChainChannelId")?,
        fun_emoji_riddle_channel_id: channel("funEmojiRiddleChannelId")?,
        fun_never_say_channel_id: channel("funNeverSayChannelId")?,
        fun_emoji_only_channel_id: channel("funEmojiOnlyChannelId")?,
        fun_image_of_day_channel_id: channel("funImageOfDayChannelId")?,
        fun_punitive_mode: punitive_mode,
        fun_reward_coins: reward("funRewardCoins"),
        fun_reward_xp: reward("funRewardXp"),
        fun_emoji_riddle_use_defaults: use_defaults.and_then(Value::as_bool).map_or(NotSet, Set),
        ..Default::default()
    })
}

/// What is really there: the bot takes an empty text for none.
fn named(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.is_empty())
}

/// The server as it is before a change, and the one that holds its games.
struct Before {
    server: ServerGames,
    data_id: String,
    /// What the bot writes a new riddle in.
    lang: Lang,
}

impl Before {
    async fn of(db: &ADb, member: &InGuild) -> Result<Self, Failure> {
        let guild_id = member.guild_id.as_str();
        let (data_id, server, lang) = tokio::join!(
            data_server(db, guild_id),
            ServerGames::read(db, guild_id),
            spoken_on(db, guild_id)
        );
        Ok(Self {
            data_id,
            server: server?.ok_or_else(unknown_server)?,
            lang,
        })
    }
}

/// Ends the change written in `transaction`: a number to guess and a riddle when these
/// games start, the riddle in its channel, the journal, and what the bot remembers.
async fn finish(
    engine: &AEngine,
    member: &InGuild,
    before: Before,
    transaction: DatabaseTransaction,
    has_number_to_guess: bool,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.as_str();
    let mut games = games(&transaction, &before.data_id).await?;
    if has_number_to_guess && games.guess_number_target == 0 {
        games = state::ActiveModel {
            guild_id: Set(before.data_id),
            guess_number_target: Set(number_to_guess()),
            ..Default::default()
        }
        .update(&transaction)
        .await?;
    }
    let after = ServerGames::read(&transaction, guild_id)
        .await?
        .ok_or_else(unknown_server)?;
    let riddles_in = named(&after.fun_emoji_riddle_channel_id);
    let is_under_way = named(&games.emoji_riddle_emojis).is_some();
    if riddles_in.is_some() && !is_under_way {
        let uses_given = after.fun_emoji_riddle_use_defaults;
        games =
            riddle_under_way::change_riddle(&transaction, &games, uses_given, before.lang).await?;
    }
    transaction.commit().await?;

    let has_moved = riddles_in != named(&before.server.fun_emoji_riddle_channel_id);
    if let (Some(channel_id), Some(emojis)) = (riddles_in, &games.emoji_riddle_emojis)
        && (has_moved || !is_under_way)
    {
        riddle_under_way::announce(guild_id, channel_id, emojis, before.lang).await;
    }

    let details = format!(
        "Configuration des salons fun modifiée. Actif: {}",
        after.fun_enabled
    );
    note(&engine.db, member, "Mise à jour Salons Fun", &details).await;
    forget_server_at_once(engine, guild_id).await;
    Ok(answer(&after, &games))
}

/// The settings of the page.
pub async fn save(
    engine: &AEngine,
    member: &InGuild,
    form: ValidationForm<FunSettings>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, member).await?;
    let before = Before::of(db, member).await?;
    let has_number_to_guess = form.has_number_to_guess();
    let transaction = db.begin().await?;
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(why_refused(form.forms()));
    }
    finish(engine, member, before, transaction, has_number_to_guess).await
}

pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if !is_truthy(&sent) {
        return Err(bad_request("api.body_missing"));
    }
    let changes = changes_in(&sent)?;
    let before = Before::of(db, &member).await?;

    let has_number_to_guess = match &changes.fun_guess_number_channel_id {
        ActiveValue::Set(channel_id) => named(channel_id).is_some(),
        _ => false,
    };
    let transaction = db.begin().await?;
    guild_core::save(&transaction, &member.guild_id, changes).await?;
    finish(&engine, &member, before, transaction, has_number_to_guess).await
}
