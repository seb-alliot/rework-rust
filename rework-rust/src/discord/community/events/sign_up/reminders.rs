//! Every minute: who signed up to an event is told it is about to start, in the channel
//! of its announcement and not in private.
use runique::{chrono::TimeDelta, prelude::*};

use crate::mention;
use base_database::db::now;
use base_discord::requests::messages::{self, Mentions, Message};
use discord_shared::{checks::failures::Failed, language::said_with, server::servers};
use entities_community_life::{
    custom_event_registration as registration,
    event::{ActiveModel, Column, Entity, EventStatus, EventType, Model},
};
use guild_core::language::spoken_on;
use guild_events::{
    on_discord::{held_on, place, start_of},
    sign_up_settings::SignUpSettings,
};

/// A mention has 23 signs at the most: 80 stay under what a message takes, and under the
/// hundred people it may notify.
const NAMED_BY_MESSAGE: usize = 80;

pub async fn send_due(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let now = now();
    let waiting = search!(Entity =>
        Kind eq EventType::Custom, Status eq EventStatus::Published,
        TriggerType eq "SCHEDULED", ReminderSentAt isnull, AnnouncementChannelId not_null)
    .all(db)
    .await?;
    for event in &waiting {
        let settings = SignUpSettings::of(event.config.as_ref());
        let (Some(before), Some(start)) = (settings.reminder, start_of(event)) else {
            continue;
        };
        let left = start - now;
        if left <= TimeDelta::zero() || left > TimeDelta::minutes(before) {
            continue;
        }
        if let Err(failure) = remind(engine, event, start, now).await {
            tracing::warn!(%failure, event_id = %event.id, "rappel d'un événement non envoyé");
        }
    }
    Ok(())
}

async fn remind(
    engine: &AEngine,
    event: &Model,
    start: NaiveDateTime,
    now: NaiveDateTime,
) -> Result<(), Failed> {
    let db = &engine.db;
    let guild_id = held_on(event).await?;
    if !servers::is_still_served(&guild_id).await || !mark(db, &event.id, Some(now)).await? {
        return Ok(());
    }
    let mut sent = false;
    let reminded = tell(db, &guild_id, event, start, &mut sent).await;
    // Nothing left: the next minute tries again. Begun, it isn't: the first ones would be
    // called twice.
    if reminded.is_err() && !sent {
        mark(db, &event.id, None).await?;
    }
    reminded
}

/// `false` when another pass did it.
async fn mark(db: &ADb, event_id: &str, sent_at: Option<NaiveDateTime>) -> Result<bool, DbErr> {
    let mut marking = Entity::update_many()
        .set(ActiveModel {
            reminder_sent_at: Set(sent_at),
            ..Default::default()
        })
        .filter(Column::Id.eq(event_id));
    if sent_at.is_some() {
        marking = marking.filter(Column::ReminderSentAt.is_null());
    }
    Ok(marking.exec(db).await?.rows_affected > 0)
}

async fn tell(
    db: &ADb,
    guild_id: &str,
    event: &Model,
    start: NaiveDateTime,
    sent: &mut bool,
) -> Result<(), Failed> {
    let signed_up = search!(registration::Entity => EventId eq event.id.as_str(), asc CreatedAt)
        .all(db)
        .await?;
    let user_ids: Vec<String> = signed_up
        .into_iter()
        .flat_map(|one| {
            let mates = one.team_member_ids.unwrap_or_default();
            [one.user_id].into_iter().chain(mates)
        })
        .collect();
    if user_ids.is_empty() {
        return Ok(());
    }
    let channel_id = place(guild_id, event.announcement_channel_id.as_deref()).await?;
    let channel_id = channel_id
        .ok_or_else(|| DbErr::Custom("salon d'annonce introuvable ou fermé au bot".to_string()))?;
    let starts = start.and_utc().timestamp().to_string();
    let values = [("title", event.title.as_str()), ("ts", &*starts)];
    let lang = spoken_on(db, guild_id).await;
    let mut told = said_with(lang, "y5_customEventRegistration_reminder", &values);
    for users in user_ids.chunks(NAMED_BY_MESSAGE) {
        let named: Vec<String> = users.iter().map(|id| mention(id)).collect();
        told.push_str(&named.join(" "));
        let message = Message::text(&*told).notifying(Mentions::Only {
            users: users.to_vec(),
            roles: Vec::new(),
        });
        messages::post(&channel_id, &message).await?;
        *sent = true;
        told.clear();
    }
    Ok(())
}
