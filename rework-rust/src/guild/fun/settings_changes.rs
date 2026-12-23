//! `PATCH /fun`: the channels and the rules of the games. When a riddle has to
//! be posted in its channel, the bot takes the whole request.
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Body, http},
    prelude::*,
    translation::t,
};
use sea_orm::{ActiveValue, TransactionTrait};

use super::{enter, games, note, number_to_guess, progress, settings};
use crate::{
    bot::relay::forward_to_bot,
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::read_column, request::json_and_request, response::Failure, sent_values::is_truthy,
    },
    entities::{fun_game_state as state, guild as server_row},
    guild::{self, access::InGuild, network::data_server},
};

/// The seconds between two confessions of a member: a day at most.
const LONGEST_WAIT: f64 = 86_400.0;

fn wrong(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

fn unknown_server() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.guild_not_found"))
}

/// The settings sent, the others left as they are. `funEnabled` isn't read:
/// the Modules page turns the games on and off.
fn changes_in(sent: &Value) -> Result<server_row::ActiveModel, Failure> {
    let wait = match sent.get("funConfessionCooldownSeconds") {
        None => NotSet,
        Some(seconds) => {
            let seconds = seconds
                .as_f64()
                .ok_or_else(|| wrong("api.confession_wait_invalid"))?;
            Set(seconds.round().clamp(0.0, LONGEST_WAIT) as i32)
        }
    };
    let channel = |name: &str| match sent.get(name) {
        None => Ok(NotSet),
        Some(Value::Null) => Ok(Set(None)),
        Some(Value::String(id)) => Ok(Set(Some(id.clone()))),
        Some(_) => Err(wrong("api.payload_invalid")),
    };
    let punitive_mode = match sent.get("funPunitiveMode") {
        None => NotSet,
        Some(Value::Bool(is_on)) => Set(*is_on),
        Some(_) => return Err(wrong("api.payload_invalid")),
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
        fun_confession_channel_id: channel("funConfessionChannelId")?,
        fun_confession_log_channel_id: channel("funConfessionLogChannelId")?,
        fun_confession_cooldown_seconds: wait,
        fun_punitive_mode: punitive_mode,
        fun_emoji_riddle_use_defaults: use_defaults.and_then(Value::as_bool).map_or(NotSet, Set),
        ..Default::default()
    })
}

/// A channel really named: the bot takes an empty identifier for none.
fn named(channel_id: &Option<String>) -> Option<&str> {
    channel_id.as_deref().filter(|id| !id.is_empty())
}

pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let (sent, request) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    if !is_truthy(&sent) {
        return Err(wrong("api.body_missing"));
    }
    let changes = changes_in(&sent)?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let before = server_row::Entity::find_by_id(guild_id)
        .one(db)
        .await?
        .ok_or_else(unknown_server)?;

    let riddles_in = match &changes.fun_emoji_riddle_channel_id {
        ActiveValue::Set(channel_id) => named(channel_id),
        _ => named(&before.fun_emoji_riddle_channel_id),
    };
    if riddles_in.is_some() {
        let riddle = read_column::<state::Entity, Option<String>>(
            db,
            state::Column::EmojiRiddleEmojis,
            (state::Column::GuildId, data_id.as_str()),
        );
        let is_under_way = riddle
            .await?
            .flatten()
            .is_some_and(|emojis| !emojis.is_empty());
        // In another channel the riddle is posted again; without one, the bot
        // draws it first.
        if !is_under_way || riddles_in != named(&before.fun_emoji_riddle_channel_id) {
            return Ok(forward_to_bot(request).await);
        }
    }

    let guesses_in = match &changes.fun_guess_number_channel_id {
        ActiveValue::Set(channel_id) => named(channel_id).is_some(),
        _ => false,
    };
    let transaction = db.begin().await?;
    guild::save(&transaction, guild_id, changes).await?;
    let mut games = games(&transaction, &data_id).await?;
    if guesses_in && games.guess_number_target == 0 {
        games = state::ActiveModel {
            guild_id: Set(data_id),
            guess_number_target: Set(number_to_guess()),
            ..Default::default()
        }
        .update(&transaction)
        .await?;
    }
    let after = server_row::Entity::find_by_id(guild_id)
        .one(&transaction)
        .await?
        .ok_or_else(unknown_server)?;
    transaction.commit().await?;

    let details = format!(
        "Configuration des salons fun modifiée. Actif: {}",
        after.fun_enabled
    );
    note(db, &member, "Mise à jour Salons Fun", &details).await;
    forget_server_at_once(&engine, guild_id).await;
    Ok(Json(json!({
        "config": settings(&after),
        "gameState": progress(&games),
    }))
    .into_response())
}
