//! `POST /fun/{game}/reset`: starts a game again. A new riddle is posted in its channel.
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{Serialize, *},
    translation::t,
};

use super::{
    GameState, ServerGames, emoji_riddles::riddle_under_way, enter, games, note, progress,
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_community_life::{fun_game_state::ActiveModel, fun_word_chain_word};
use guild_core::{access::InGuild, language::spoken_on, network::data_server};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestartAnswer<'a> {
    pub success: bool,
    pub game_state: GameState<'a>,
}

/// Writes `changes` where the games of the server stand, and tells the journal.
async fn restarted(
    engine: &AEngine,
    member: &InGuild,
    changes: ActiveModel,
    action: &str,
    details: &str,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    // A server that never played has no line yet.
    games(db, &data_id).await?;
    let transaction = db.begin().await?;
    if matches!(changes.word_chain_last_word, Set(None)) {
        // The words of the chain may be played again.
        fun_word_chain_word::Entity::delete_many()
            .filter(fun_word_chain_word::Column::GuildId.eq(data_id.as_str()))
            .exec(&transaction)
            .await?;
    }
    let games = ActiveModel {
        guild_id: Set(data_id),
        ..changes
    }
    .update(&transaction)
    .await?;
    transaction.commit().await?;

    note(db, member, action, details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(Json(RestartAnswer {
        success: true,
        game_state: progress(&games),
    })
    .into_response())
}

/// `POST /fun/counting/reset`: back to 0. The record stays.
pub async fn counting(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let changes = ActiveModel {
        counting_current: Set(0),
        counting_last_user_id: Set(None),
        ..Default::default()
    };
    let details = "Le comptage a été réinitialisé à 0 depuis le dashboard.";
    restarted(
        &engine,
        &member,
        changes,
        "Réinitialisation Comptage",
        details,
    )
    .await
}

/// `POST /fun/guess-number/reset`: another number to guess.
pub async fn number_to_guess(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let changes = ActiveModel {
        guess_number_target: Set(super::number_to_guess()),
        ..Default::default()
    };
    let details = "Un nouveau nombre mystère a été généré depuis le dashboard.";
    let action = "Réinitialisation Nombre Mystère";
    restarted(&engine, &member, changes, action, details).await
}

/// `POST /fun/word-chain/reset`: any word may come first.
pub async fn word_chain(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let changes = ActiveModel {
        word_chain_last_word: Set(None),
        word_chain_last_user_id: Set(None),
        word_chain_length: Set(0),
        ..Default::default()
    };
    let details = "La chaîne de mots a été réinitialisée depuis le dashboard.";
    let action = "Réinitialisation Chaîne de mots";
    restarted(&engine, &member, changes, action, details).await
}

/// `POST /fun/emoji-riddle/reset`: another riddle, shown in its channel.
pub async fn emoji_riddle(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member).await?;
    let server = ServerGames::read(db, guild_id)
        .await?
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.guild_not_found")))?;
    let (data_id, lang) = tokio::join!(data_server(db, guild_id), spoken_on(db, guild_id));

    let before = games(db, &data_id).await?;
    let uses_given = server.fun_emoji_riddle_use_defaults;
    let games = riddle_under_way::change_riddle(db, &before, uses_given, lang).await?;

    let channel_id = server.fun_emoji_riddle_channel_id.as_deref();
    if let (Some(channel_id), Some(emojis)) = (
        channel_id.filter(|id| !id.is_empty()),
        &games.emoji_riddle_emojis,
    ) {
        riddle_under_way::announce(guild_id, channel_id, emojis, lang).await;
    }
    let details = "Un nouveau rébus emoji a été généré depuis le dashboard.";
    note(db, &member, "Nouveau Rébus Emoji", details).await;
    forget_server_at_once(&engine, guild_id).await;
    Ok(Json(RestartAnswer {
        success: true,
        game_state: progress(&games),
    })
    .into_response())
}
