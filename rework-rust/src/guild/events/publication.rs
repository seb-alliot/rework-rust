//! `POST /events/{event_id}/publish`: the event is posted on Discord.
use runique::prelude::{serde_json::json, *};
use runique::sea_orm::ActiveValue;

use super::{EventInPath, bad_request, own_event, tell_change};
use crate::on_discord::{
    RUNNING, announcement, described, embed, place,
    planned_event::{self, is_announced},
    seasons, take_away,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::{db::now, whole_row::whole_row};
use base_discord::requests::messages::{
    self, Message,
    components::{Button, Component, Style},
};
use base_web::response::Failure;
use entities_community_life::event::{ActiveModel, Entity, EventStatus, EventType, Model};
use guild_core::access::InGuild;

/// The opening message of a flag hunt.
async fn flag_hunt(guild_id: &str, event: &Model) -> Message {
    let own = described(guild_id, event.description.as_deref()).await;
    let usual = "Le CTF a commencé ! Trouvez les flags et soumettez-les.";
    let title = format!("🚩 Capture The Flag : {}", event.title);
    let shown = embed(&title, Some(own.unwrap_or_else(|| usual.into())), RUNNING);
    let id = &event.id;
    let buttons = vec![
        Button::new(
            Style::Primary,
            format!("event-ctf-submit-flag-btn:{id}"),
            "🚩 Soumettre un Flag",
        ),
        Button::new(
            Style::Secondary,
            format!("event-ctf-progress-btn:{id}"),
            "🎯 Ma Progression",
        ),
        Button::new(
            Style::Success,
            format!("event-ctf-leaderboard-btn:{id}"),
            "📊 Classement",
        ),
    ];
    Message::embed(shown).with_components(vec![Component::buttons(buttons)])
}

/// The message a quiz waits on before its first question.
async fn quiz(guild_id: &str, event: &Model) -> Message {
    let own = described(guild_id, event.description.as_deref()).await;
    let usual = "Un nouvel événement commence ! Préparez-vous.";
    let title = format!("🎉 Événement : {}", event.title);
    let mut shown = embed(&title, Some(own.unwrap_or_else(|| usual.into())), RUNNING);
    let waiting = "⌛ En attente du lancement...";
    shown.fields = vec![("Statut".into(), waiting.into(), true)];
    Message::embed(shown)
}

async fn save(engine: &AEngine, id: &str, changes: ActiveModel) -> Result<Model, DbErr> {
    let changes = ActiveModel {
        id: ActiveValue::Unchanged(id.to_string()),
        updated_at: Set(now()),
        ..changes
    };
    changes.update(&engine.db).await
}

/// Posts the event played in a channel, under way or waiting for its first question.
async fn open(engine: &AEngine, guild_id: &str, event: &Model) -> Result<Model, Failure> {
    let (status, message_id) = match event.kind {
        EventType::Advent | EventType::EggHunt => {
            let message_id = seasons::open(&engine.db, guild_id, event).await?;
            (EventStatus::Ongoing, message_id)
        }
        _ => {
            let channel_id = place(guild_id, event.channel_id.as_deref()).await?;
            let channel_id =
                channel_id.ok_or_else(|| bad_request("api.event_channel_not_found"))?;
            let (status, message) = if event.kind == EventType::Ctf {
                (EventStatus::Ongoing, flag_hunt(guild_id, event).await)
            } else {
                (EventStatus::Published, quiz(guild_id, event).await)
            };
            let message_id = messages::post(&channel_id, &message).await?;
            (status, Some(message_id))
        }
    };
    let changes = ActiveModel {
        status: Set(status),
        message_id: Set(message_id),
        ..Default::default()
    };
    Ok(save(engine, &event.id, changes).await?)
}

/// Announces an event to sign up to, with the one planned on Discord. Published again,
/// its announcement takes the place of the one before.
async fn announced(
    engine: &AEngine,
    guild_id: &str,
    event: &Model,
) -> Result<(Model, Option<String>), Failure> {
    let db = &engine.db;
    planned_event::follow(db, guild_id, &event.id, true).await?;
    // Read again: the announcement leads to the planned event.
    let event = search!(Entity => Id eq event.id.as_str()).first(db).await?;
    let event = event.ok_or_else(super::event_not_found)?;
    let is_silent = event
        .config
        .as_ref()
        .is_some_and(|config| config["sendEmbed"] == false);
    let mut changes = ActiveModel {
        status: Set(EventStatus::Published),
        ..Default::default()
    };
    let mut message_id = None;
    if !is_silent {
        let channel = event.announcement_channel_id.as_deref();
        if channel.is_none_or(str::is_empty) {
            return Err(bad_request("api.event_announcement_missing"));
        }
        let posted = announcement::post(db, guild_id, &event).await?;
        changes.announcement_message_id = Set(Some(posted.clone()));
        message_id = Some(posted);
    }
    let published = save(engine, &event.id, changes).await?;
    if message_id.is_some() {
        let channel = event.announcement_channel_id.as_deref();
        let previous = event.announcement_message_id.as_deref();
        take_away(guild_id, channel, previous).await;
    }
    let told = BusinessEvent::EventPublished {
        event_id: published.id.clone(),
        title: published.title.clone(),
        channel_id: message_id
            .as_ref()
            .and(published.announcement_channel_id.clone()),
    };
    announce(guild_id, &told);
    Ok((published, message_id))
}

pub async fn publish(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.as_str();
    let event = own_event(&engine.db, &member, &event_id).await?;
    let event = if is_announced(&event.kind) {
        let (event, message_id) = announced(&engine, guild_id, &event).await?;
        json!({ "event": whole_row(&event), "messageId": message_id })
    } else {
        whole_row(&open(&engine, guild_id, &event).await?)
    };
    tell_change(&engine, guild_id).await;
    Ok(Json(json!({ "event": event })).into_response())
}
