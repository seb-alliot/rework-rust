//! `POST /fun/{game}/reset`: starts a game again. The riddle isn't among them:
//! the bot posts the new one in its channel.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{enter, games, note, progress};
use base::{cache::shared_with_bot::forget_server_at_once, common::web::response::Failure};
use entities_community_life::fun_game_state::ActiveModel;
use guild_core::{access::InGuild, network::data_server};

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
    let games = ActiveModel {
        guild_id: Set(data_id),
        ..changes
    }
    .update(db)
    .await?;

    note(db, member, action, details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true, "gameState": progress(&games) })).into_response())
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
        ..Default::default()
    };
    let details = "La chaîne de mots a été réinitialisée depuis le dashboard.";
    let action = "Réinitialisation Chaîne de mots";
    restarted(&engine, &member, changes, action, details).await
}
