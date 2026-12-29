//! What Discord shows of a tournament. Its message is written here while members sign up;
//! once it has started, the bot draws the board on it, posts the votes of the matches and
//! follows the live draw.
// Bot: tournamentsService.ts.
pub mod planned_event;
pub mod sign_up_message;
mod texts;

use runique::{prelude::*, utils::aliases::ADb};

use crate::held::{REGISTRATION, is_started};
use base_bot::told::{
    after_write::{TOURNAMENT, tell_bot_about},
    live_updates::{self, tell_pages},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{requests::messages, server_content::channels};
use base_scheduling::background::run_in_background;
use base_settings::SETTINGS;
use entities_community_life::tournament::{Entity, Model};

/// What the bot goes by to do its part.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Followed {
    tournament_id: String,
}

/// The public page of a tournament, open without an account.
pub fn public_page(guild_id: &str, tournament_id: &str) -> String {
    format!(
        "{}/{guild_id}/brackets/{tournament_id}",
        SETTINGS.dashboard_url
    )
}

/// Has the bot bring what it shows of a tournament that started to what it is now: its
/// message, its votes, its draw, and the bets on the matches just played.
pub fn tell_bot(guild_id: &str, tournament_id: &str) {
    let followed = Followed {
        tournament_id: tournament_id.to_string(),
    };
    tell_bot_about(guild_id, TOURNAMENT, followed);
}

/// Has the pages open on the server read the tournaments again.
pub async fn tell_change(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    tell_pages(guild_id, live_updates::TOURNAMENTS);
}

/// Tells that `tournament`, as it is now, changed: the pages, then its message aside.
pub async fn changed(engine: &AEngine, guild_id: &str, tournament: &Model) {
    tell_change(engine, guild_id).await;
    if is_started(tournament) {
        tell_bot(guild_id, &tournament.id);
        return;
    }
    let (db, guild_id) = (engine.db.clone(), guild_id.to_string());
    let tournament_id = tournament.id.clone();
    run_in_background("message d'un tournoi", async move {
        refresh(&db, &guild_id, &tournament_id).await
    });
}

/// Writes the message again as the tournament is now.
async fn refresh(db: &ADb, guild_id: &str, tournament_id: &str) -> Result<(), DbErr> {
    let tournament = search!(Entity => Id eq tournament_id).first(db).await?;
    // It may have started meanwhile: the bot was told.
    let Some(tournament) = tournament.filter(|tournament| !is_started(tournament)) else {
        return Ok(());
    };
    let (Some(channel_id), Some(message_id)) = (&tournament.channel_id, &tournament.message_id)
    else {
        return Ok(());
    };
    let message = sign_up_message::written(db, guild_id, &tournament).await?;
    let written = async {
        match channels::to_write_in(guild_id, channel_id).await? {
            Some(_) => messages::edit(channel_id, message_id, &message).await,
            None => Ok(()),
        }
    };
    if let Err(error) = written.await {
        tracing::warn!(%error, tournament_id, "message d'un tournoi non mis à jour");
    }
    Ok(())
}

/// Takes a message of the tournament away. Discord refusing it is only logged.
pub async fn take_away(guild_id: &str, channel_id: Option<&str>, message_id: Option<&str>) {
    let (Some(channel_id), Some(message_id)) = (channel_id, message_id) else {
        return;
    };
    let removed = async {
        match channels::to_write_in(guild_id, channel_id).await? {
            Some(_) => messages::remove(channel_id, message_id, "").await,
            None => Ok(()),
        }
    };
    if let Err(error) = removed.await {
        tracing::warn!(%error, guild_id, "message d'un tournoi non supprimé");
    }
}

/// Posts the message members sign up with, as it is once the tournament is open; `None`
/// when the bot can't write there.
pub async fn post(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    tournament: &Model,
) -> Result<Option<String>, DbErr> {
    let opened = Model {
        status: REGISTRATION.to_string(),
        ..tournament.clone()
    };
    let message = sign_up_message::written(db, guild_id, &opened).await?;
    let posted = async {
        match channels::to_write_in(guild_id, channel_id).await? {
            Some(_) => messages::post(channel_id, &message).await.map(Some),
            None => Ok(None),
        }
    };
    Ok(posted.await.unwrap_or_else(|error| {
        let tournament_id = &tournament.id;
        tracing::warn!(%error, tournament_id, "message d'un tournoi non publié");
        None
    }))
}
