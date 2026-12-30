//! `DELETE /suggestions/{suggestion_id}` and `POST /suggestions/refresh`.
use runique::prelude::{serde_json::json, *};

use super::{
    decisions::{reward_of, tell_changed},
    message_search, overview,
    public_message::{self, Look, MOST_REFRESHED},
    settings_changes::enter,
    voters::{SuggestionInPath, not_found},
};
use base_discord::{
    DiscordError,
    requests::messages,
    server_content::{channel_changes, channels},
};
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_community_life::{
    suggestion::{Entity, Model},
    suggestion_config as config,
};
use guild_core::{access::InGuild, journal, network::data_server};
use guild_progression::member_gains;

/// How much of the suggestion the journal keeps.
const TOLD: usize = 200;

/// Takes the message of the suggestion away from Discord, and its thread.
async fn take_away(suggestion: &Model) -> Result<(), DiscordError> {
    let (channel_id, message_id) = (
        suggestion.channel_id.as_deref(),
        suggestion.message_id.as_deref(),
    );
    let posted = message_search::find(&suggestion.id, channel_id, message_id).await?;
    if let Some(posted) = posted {
        messages::remove(&posted.channel_id, &posted.message_id, "").await?;
    }
    Ok(())
}

async fn take_thread_away(thread_id: &str) -> Result<(), DiscordError> {
    let thread = channels::read(thread_id).await?;
    if thread.is_some_and(|thread| thread.is_thread()) {
        channel_changes::remove(thread_id, "").await?;
    }
    Ok(())
}

/// `DELETE /suggestions/{suggestion_id}`: one said twice, or an abuse. Its reward goes
/// with it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(asked): Path<SuggestionInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter(db, &member).await?;
    let id = asked.checked()?;
    let data_id = data_server(db, guild_id).await;
    let suggestion = search!(Entity => Id eq id.as_str(), GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(not_found)?;

    // What Discord keeps doesn't stop the removal.
    if let Err(error) = take_away(&suggestion).await {
        tracing::warn!(%error, id, "message de la suggestion non supprimé");
    }
    let thread_id = suggestion.thread_id.as_deref();
    if let Some(thread_id) = thread_id.filter(|id| !id.is_empty())
        && let Err(error) = take_thread_away(thread_id).await
    {
        tracing::warn!(%error, thread_id, "fil de la suggestion non supprimé");
    }
    // Removed twice at once, its reward is taken back once.
    let removed = Entity::delete_by_id(id.as_str()).exec(db).await?;
    if removed.rows_affected == 0 {
        return Err(not_found());
    }
    let author = suggestion.user_id.as_str();
    member_gains::take_back(&engine, guild_id, author, reward_of(&suggestion)).await;
    tell_changed(guild_id);

    let details = format!(
        "Suggestion {id} de {} ({author}) supprimée : « {} ».",
        suggestion.username,
        cut_text(&suggestion.content, TOLD)
    );
    let entry = journal::Entry {
        module: "Suggestions",
        action: "Suppression suggestion",
        details: &details,
        kind: "Manuel",
        channel_id: suggestion.channel_id.as_deref(),
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "deleted": true })).into_response())
}

/// `POST /suggestions/refresh`: the messages already posted take the look of today. One
/// at a time is too long for the page to wait: it is told how many.
pub async fn refresh(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.clone();
    enter(db, &member).await?;
    let data_id = data_server(db, &guild_id).await;
    let posted = public_message::published(&data_id, None).count(db).await?;
    let total = Ord::min(posted, MOST_REFRESHED);
    let saved = search!(config::Entity => GuildId eq guild_id.as_str())
        .first(db)
        .await?;
    let votes = overview::settings(saved.as_ref(), None).vote_while_approved;

    let details = format!("{total} message(s) repris au format actuel.");
    let action = "Mise à jour des messages de suggestions";
    journal::note_by_hand(db, &member, "Suggestions", action, &details).await;
    let engine = engine.clone();
    run_in_background("messages des suggestions", async move {
        let db = &engine.db;
        let look = Look::of(db, &guild_id, votes).await;
        public_message::refresh_all(db, &look, &data_id, None).await
    });
    Ok((StatusCode::ACCEPTED, Json(json!({ "total": total }))).into_response())
}
