//! Every minute: the eggs that are due, those that fly away, and the calendars and hunts
//! that are over.
use runique::prelude::*;

use super::{
    calendar::{Today, today},
    eggs,
};
use crate::EVENTS;
use base_database::db::now;
use base_writing::sent_values::{date_in, text};
use discord_shared::{
    checks::failures::Failed,
    server::servers::{is_served_here, is_still_served, runs},
};
use entities_community_life::event::{Entity, EventStatus, EventType, Model};
use guild_events::{closing::close_and_tell, on_discord::held_on, seasonal_settings};

pub async fn run(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let kinds = vec![EventType::Advent, EventType::EggHunt];
    let running = search!(Entity => Status eq EventStatus::Ongoing, Kind in (kinds))
        .all(db)
        .await?;
    for event in running {
        let event_id = event.id.clone();
        if let Err(failure) = go_on(engine, event).await {
            tracing::error!(%failure, event_id, "cycle d'un événement saisonnier en échec");
        }
    }
    Ok(eggs::take_flown(db, is_served_here).await?)
}

async fn go_on(engine: &AEngine, event: Model) -> Result<(), Failed> {
    let db = &engine.db;
    let guild_id = held_on(&event).await?;
    if !is_still_served(&guild_id).await || !runs(engine, &guild_id, EVENTS).await? {
        return Ok(());
    }
    if event.kind == EventType::Advent {
        let settings = seasonal_settings::advent(event.config.as_ref());
        if matches!(today(db, &guild_id, &settings).await?, Today::Over) {
            close_and_tell(engine, &guild_id, event).await?;
        }
        return Ok(());
    }
    let settings = seasonal_settings::egg_hunt(event.config.as_ref());
    let moment = |name: &str| date_in(text(settings.get(name))).unwrap_or_default();
    if now() >= moment("endAt") {
        close_and_tell(engine, &guild_id, event).await?;
    } else if now() >= moment("startAt") {
        eggs::hide_due(db, &guild_id, &event, &settings).await?;
    }
    Ok(())
}
