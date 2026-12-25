//! `PATCH /fun`: the channels and the rules of the games. When a riddle has to
//! be posted in its channel, the bot takes the whole request.
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Body, http},
    prelude::*,
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::{ActiveValue, DatabaseTransaction, TransactionTrait};

use super::{enter, games, note, number_to_guess, progress, settings};
use crate::formulaires::FunSettings;
use base::{
    bot::relay::forward_to_bot,
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::read_column,
        web::{request::json_and_request, response::Failure, sent_values::is_truthy},
    },
};
use entities_community_life::fun_game_state as state;
use entities_servers::guild as server_row;
use form_shared::why_refused;
use guild_core::{access::InGuild, network::data_server};

fn bad_request(why: &str) -> Failure {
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
                .ok_or_else(|| bad_request("api.confession_wait_invalid"))?;
            Set(seconds.round().clamp(0.0, FunSettings::LONGEST_WAIT.into()) as i32)
        }
    };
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

/// The server as it is before a change, and the one that holds its games.
struct Before {
    server: server_row::Model,
    data_id: String,
}

impl Before {
    async fn of(db: &ADb, member: &InGuild) -> Result<Self, Failure> {
        let guild_id = member.guild_id.as_str();
        Ok(Self {
            data_id: data_server(db, guild_id).await,
            server: server_row::Entity::find_by_id(guild_id)
                .one(db)
                .await?
                .ok_or_else(unknown_server)?,
        })
    }

    /// Whether a riddle has to be posted in `riddles_in`: the bot then saves the change.
    async fn is_for_bot(&self, db: &ADb, riddles_in: Option<&str>) -> Result<bool, DbErr> {
        if riddles_in.is_none() {
            return Ok(false);
        }
        let riddle = read_column::<state::Entity, Option<String>>(
            db,
            state::Column::EmojiRiddleEmojis,
            (state::Column::GuildId, self.data_id.as_str()),
        );
        let is_under_way = riddle
            .await?
            .flatten()
            .is_some_and(|emojis| !emojis.is_empty());
        // In another channel the riddle is posted again; without one, the bot
        // draws it first.
        Ok(!is_under_way || riddles_in != named(&self.server.fun_emoji_riddle_channel_id))
    }
}

/// Ends the change written in `transaction`: a number to guess when the game starts,
/// the journal, and what the bot remembers.
async fn finish(
    engine: &AEngine,
    member: &InGuild,
    data_id: String,
    transaction: DatabaseTransaction,
    has_number_to_guess: bool,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.as_str();
    let mut games = games(&transaction, &data_id).await?;
    if has_number_to_guess && games.guess_number_target == 0 {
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
    note(&engine.db, member, "Mise à jour Salons Fun", &details).await;
    forget_server_at_once(engine, guild_id).await;
    Ok(Json(json!({
        "config": settings(&after),
        "gameState": progress(&games),
    }))
    .into_response())
}

/// The settings of the page. `request` is the one of the member, for the bot when it is
/// the one that saves them.
pub async fn save(
    engine: &AEngine,
    member: &InGuild,
    form: ValidationForm<FunSettings>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, member).await?;
    let before = Before::of(db, member).await?;
    if before.is_for_bot(db, form.riddles_in().as_deref()).await? {
        return Ok(forward_to_bot(request).await);
    }
    let has_number_to_guess = form.has_number_to_guess();
    let transaction = db.begin().await?;
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(why_refused(form.forms()));
    }
    finish(
        engine,
        member,
        before.data_id,
        transaction,
        has_number_to_guess,
    )
    .await
}

pub async fn save_settings(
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
        return Err(bad_request("api.body_missing"));
    }
    let changes = changes_in(&sent)?;
    let before = Before::of(db, &member).await?;

    let riddles_in = match &changes.fun_emoji_riddle_channel_id {
        ActiveValue::Set(channel_id) => named(channel_id),
        _ => named(&before.server.fun_emoji_riddle_channel_id),
    };
    if before.is_for_bot(db, riddles_in).await? {
        return Ok(forward_to_bot(request).await);
    }

    let has_number_to_guess = match &changes.fun_guess_number_channel_id {
        ActiveValue::Set(channel_id) => named(channel_id).is_some(),
        _ => false,
    };
    let transaction = db.begin().await?;
    guild_core::save(&transaction, &member.guild_id, changes).await?;
    finish(
        &engine,
        &member,
        before.data_id,
        transaction,
        has_number_to_guess,
    )
    .await
}
