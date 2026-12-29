//! The event planned on Discord for a tournament that has a date, until it is over.
use runique::chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{held::REGISTRATION, loading::RUNNING};
use base_database::db::now;
use base_discord::server_content::server;
use base_scheduling::background::run_in_background;
use entities_community_life::tournament::{ActiveModel, Column, Entity, Model};
use guild_core::mirrored_events::{self, Mirrored, Told};

const LASTS: TimeDelta = TimeDelta::hours(4);

fn wanted(guild_id: &str, tournament: &Model, channel_name: &str) -> Option<Mirrored> {
    let is_live = tournament.status == RUNNING;
    let starts_at = tournament.scheduled_at?;
    if !is_live && tournament.status != REGISTRATION {
        return None;
    }
    let told = Told {
        title: &tournament.title,
        description: Some(&tournament.description),
        guild_id,
        channel_id: tournament.channel_id.as_deref(),
        channel_name,
        message_id: tournament.message_id.as_deref(),
    };
    let mut event = Mirrored::leading_to(&told, starts_at, LASTS);
    event.is_live = is_live;
    if is_live {
        // Nobody knows when it ends: it lasts as long as it is played.
        event.ends_at = Ord::max(event.ends_at, now() + LASTS);
    }
    Some(event)
}

/// Keeps the identifier of the planned event; `false` when the tournament changed
/// meanwhile.
async fn keep(db: &ADb, tournament: &Model, planned_id: Option<String>) -> Result<bool, DbErr> {
    let known = match tournament.discord_event_id.as_deref() {
        Some(id) => Column::DiscordEventId.eq(id),
        None => Column::DiscordEventId.is_null(),
    };
    let kept = Entity::update_many()
        .set(ActiveModel {
            discord_event_id: Set(planned_id),
            ..Default::default()
        })
        .filter(Column::Id.eq(&tournament.id))
        .filter(Column::Status.eq(&tournament.status))
        .filter(known)
        .exec(db)
        .await?;
    Ok(kept.rows_affected > 0)
}

async fn follow(db: &ADb, guild_id: &str, tournament_id: &str) -> Result<(), DbErr> {
    let Some(tournament) = search!(Entity => Id eq tournament_id).first(db).await? else {
        return Ok(());
    };
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let channel_id = tournament.channel_id.as_deref();
    let channel = server.and_then(|server| server.channel(channel_id?));
    let channel_name = channel.map_or("", |channel| channel.name.as_str());
    let wanted = wanted(guild_id, &tournament, channel_name);

    let current = tournament.discord_event_id.as_deref();
    let tournament = &tournament;
    let save = |planned_id| keep(db, tournament, planned_id);
    mirrored_events::follow(guild_id, current, wanted.as_ref(), save).await;
    Ok(())
}

/// Brings the planned event to what the tournament is, aside: Discord limits events
/// strictly, and the staff doesn't have to wait for it.
pub fn follow_aside(engine: &AEngine, guild_id: &str, tournament_id: &str) {
    let (db, guild_id) = (engine.db.clone(), guild_id.to_string());
    let tournament_id = tournament_id.to_string();
    run_in_background("événement planifié d'un tournoi", async move {
        follow(&db, &guild_id, &tournament_id).await
    });
}

/// Takes it away with the tournament.
pub fn remove_aside(guild_id: &str, planned_id: Option<String>) {
    let guild_id = guild_id.to_string();
    run_in_background("événement planifié d'un tournoi", async move {
        mirrored_events::remove(&guild_id, planned_id.as_deref()).await;
        Ok::<(), DbErr>(())
    });
}
