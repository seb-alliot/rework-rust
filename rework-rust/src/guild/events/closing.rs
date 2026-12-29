//! `POST /events/{event_id}/finish` and `DELETE /events/{event_id}`: the event is over,
//! or goes with what Discord shows of it.
use runique::prelude::{serde_json::json, *};

use super::{EventInPath, bad_request, own_event, tell_change, tournament};
use crate::on_discord::{
    OVER, embed, place, planned_event, quiz_message::right_answer, seasons, take_away,
};
use base_database::db::now;
use base_discord::requests::messages::{
    self, Message,
    components::{Button, Component, Style},
};
use base_scheduling::background::run_in_background;
use base_settings::SETTINGS;
use base_web::response::Failure;
use entities_community_life::{
    event::{ActiveModel, Column, Entity, EventStatus, EventType, Model},
    event_participant as participant, event_quiz_question as question,
};
use guild_core::{access::InGuild, features::sections::admins_only, mirrored_events};

/// How many the final ranking names.
const NAMED: u64 = 10;

async fn end(engine: &AEngine, id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            status: Set(EventStatus::Completed),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(id))
        .exec(&engine.db)
        .await?;
    Ok(())
}

/// Ends the event, and says it where it was played.
pub(crate) async fn close(engine: &AEngine, guild_id: &str, event: Model) -> Result<(), Failure> {
    let db = &engine.db;
    let event_id = event.id.clone();
    match event.kind {
        EventType::Custom => {
            end(engine, &event_id).await?;
            planned_event::follow_aside(engine, guild_id, &event_id);
        }
        EventType::Tournament => {
            end(engine, &event_id).await?;
            tournament::podium::announce(engine, guild_id, event).await?;
            planned_event::follow_aside(engine, guild_id, &event_id);
        }
        // Ended first: no egg is hidden while it closes.
        EventType::Advent | EventType::EggHunt => {
            end(engine, &event_id).await?;
            seasons::close(db, guild_id, &event).await?;
        }
        EventType::Quiz | EventType::Ctf => {
            if event.message_id.is_none() {
                return Err(bad_request("api.quiz_unpublished"));
            }
            let channel_id = place(guild_id, event.channel_id.as_deref()).await?;
            let channel_id =
                channel_id.ok_or_else(|| bad_request("api.event_channel_not_found"))?;
            let message = results(engine, guild_id, &event).await?;
            let message_id = event.message_id.as_deref();
            messages::edit_or_post(&channel_id, message_id, &message).await?;
            end(engine, &event_id).await?;
        }
    }
    Ok(())
}

/// The final ranking of a quiz or of a flag hunt.
async fn results(engine: &AEngine, guild_id: &str, event: &Model) -> Result<Message, DbErr> {
    let db = &engine.db;
    let id = event.id.as_str();
    let first = search!(participant::Entity => EventId eq id, desc Score, asc LastSolveAt)
        .limit(NAMED)
        .all(db)
        .await?;
    let lines: Vec<String> = first
        .iter()
        .zip(1..)
        .map(|(player, rank): (_, usize)| {
            let tag = player.user_tag.as_deref().filter(|tag| !tag.is_empty());
            let name = tag.unwrap_or(&player.user_id);
            format!("{rank}. **{name}** — {} pts", player.score)
        })
        .collect();
    let ranking = if lines.is_empty() {
        "Aucun participant.".to_string()
    } else {
        lines.join("\n")
    };
    let said = format!("Bravo à tous les participants !\n\n**Classement Final :**\n{ranking}");
    if event.kind == EventType::Ctf {
        let title = format!("🏆 Capture The Flag terminé : {}", event.title);
        let shown = embed(&title, Some(said), OVER);
        return Ok(Message::embed(shown).with_components(Vec::new()));
    }

    let last = search!(question::Entity => EventId eq id, desc SortOrder)
        .first(db)
        .await?;
    let said = last.map_or_else(
        || said.clone(),
        |last| {
            let right = right_answer(&last);
            format!("✅ La bonne réponse à la dernière question était : **{right}**\n\n{said}")
        },
    );
    let title = format!("🏆 Événement terminé : {}", event.title);
    let page = format!(
        "{}/dashboard/{guild_id}/events/control/{id}",
        SETTINGS.dashboard_url
    );
    let buttons = vec![
        Button::new(
            Style::Secondary,
            format!("event-stats:{id}"),
            "📊 Stats/Analytics",
        ),
        Button::new(
            Style::Primary,
            format!("event-result-page:{id}:0"),
            "🔍 Détails",
        ),
        Button::link(page, "Ouvrir Dashboard"),
    ];
    let shown = embed(&title, Some(said), OVER);
    Ok(Message::embed(shown).with_components(vec![Component::buttons(buttons)]))
}

/// `POST …/finish`
pub async fn finish(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.as_str();
    let event = own_event(&engine.db, &member, &event_id).await?;
    close(&engine, guild_id, event).await?;
    tell_change(&engine, guild_id).await;
    Ok(Json(json!({ "status": "completed" })).into_response())
}

/// `DELETE /events/{event_id}`: Discord's messages first, the event would no longer say
/// where they are.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    // The page lets every member ask, and be told why not.
    if !member.access.can_manage_settings() {
        return Err(admins_only());
    }
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let event = own_event(db, &member, &event_id).await?;
    if event.kind == EventType::EggHunt {
        seasons::take_eggs(db, guild_id, &event.id).await?;
    }
    let message_id = event.message_id.as_deref();
    take_away(guild_id, event.channel_id.as_deref(), message_id).await;
    Entity::delete_by_id(&event.id).exec(db).await?;

    if let Some(planned_id) = event.discord_event_id {
        let guild_id = guild_id.to_string();
        run_in_background("événement planifié", async move {
            mirrored_events::remove(&guild_id, Some(&planned_id)).await;
            Ok::<(), DbErr>(())
        });
    }
    let channel_id = event.announcement_channel_id.as_deref();
    take_away(
        guild_id,
        channel_id,
        event.announcement_message_id.as_deref(),
    )
    .await;
    tell_change(&engine, guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}
