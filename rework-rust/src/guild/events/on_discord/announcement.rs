//! The announcement of a custom event or of a quick tournament, with the button to sign
//! up. It follows the event when it changes, and goes with it.
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use super::{
    RUNNING, described, embed, place,
    planned_event::{self, is_announced, start_of},
    take_away,
};
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::messages::{
        self, Message,
        components::{Button, Component, Style},
    },
    server_content::scheduled_events,
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use base_writing::sent_values::number;
use entities_community_life::event::{ActiveModel, Column, Entity, EventType, Model};
use guild_core::language::spoken_on;

const MOST_ENTRIES: f64 = 1000.0;
const LARGEST_TEAM: f64 = 10.0;

/// A whole number of the settings, within what is allowed; 0 when it can't be read.
fn setting(config: Option<&Value>, name: &str, most: f64) -> i64 {
    let sent = config.and_then(|config| config.get(name));
    number(sent).map_or(0, |number| number.trunc().clamp(0.0, most) as i64)
}

pub(crate) fn tournament_page(guild_id: &str, event_id: &str) -> String {
    format!(
        "{}/{guild_id}/tournaments/{event_id}",
        SETTINGS.dashboard_url
    )
}

async fn message(db: &ADb, guild_id: &str, event: &Model) -> Message {
    let description = described(guild_id, event.description.as_deref()).await;
    let mut embed = embed(&format!("📅 {}", event.title), description, RUNNING);
    let mut tell = |name: &str, value: String, beside: bool| {
        embed.fields.push((name.to_string(), value, beside));
    };
    if let Some(start) = start_of(event) {
        let start = start.and_utc().timestamp();
        tell("🕒 Date", format!("<t:{start}:F>"), true);
    }
    if event.kind == EventType::Custom {
        let config = event.config.as_ref();
        let places = setting(config, "maxEntries", MOST_ENTRIES);
        if places > 0 {
            tell("Places", places.to_string(), true);
        }
        let team = setting(config, "teamSize", LARGEST_TEAM);
        if team > 1 {
            let lang = spoken_on(db, guild_id).await;
            let size = lang
                .get("bot.evt_team_field_value")
                .replace("{size}", &team.to_string());
            tell(&lang.get("bot.evt_team_field"), size, true);
        }
    }
    let how = if event.form_id.is_some() {
        "Cliquez sur S'inscrire pour remplir le formulaire."
    } else {
        "Cliquez sur S'inscrire pour vous enregistrer."
    };
    tell("📝 Inscription", how.to_string(), false);

    let sign_up = format!("event-custom-register:{}", event.id);
    let mut buttons = vec![Button::new(Style::Primary, sign_up, "📝 S'inscrire")];
    if event.kind == EventType::Tournament {
        // Its public page reads the server the event is saved under.
        let page = tournament_page(&event.guild_id, &event.id);
        buttons.push(Button::link(page, "🏆 Suivre le tournoi"));
    }
    // The staff may have removed it from Discord: no dead link.
    if let Some(planned_id) = event.discord_event_id.as_deref()
        && let Ok(Some(planned)) = scheduled_events::read(guild_id, planned_id).await
    {
        let url = format!("https://discord.com/events/{guild_id}/{}", planned.id);
        tell(
            "📅 Événement Discord",
            format!("[Cliquez ici]({url})"),
            true,
        );
        buttons.push(Button::link(url, "📅 Voir l'événement Discord"));
    }
    Message::embed(embed).with_components(vec![Component::buttons(buttons)])
}

/// Posts the announcement; gives its identifier.
pub(crate) async fn post(db: &ADb, guild_id: &str, event: &Model) -> Result<String, Failure> {
    let channel_id = place(guild_id, event.announcement_channel_id.as_deref()).await?;
    let channel_id =
        channel_id.ok_or_else(|| crate::bad_request("api.event_announcement_closed"))?;
    let message = message(db, guild_id, event).await;
    Ok(messages::post(&channel_id, &message).await?)
}

/// Writes the announcement again where it is, or moves it when its channel changed.
async fn refresh(
    db: &ADb,
    guild_id: &str,
    event_id: &str,
    previous_channel: Option<&str>,
) -> Result<(), Failure> {
    let event = search!(Entity => Id eq event_id).first(db).await?;
    let Some(event) = event.filter(|event| is_announced(&event.kind)) else {
        return Ok(());
    };
    let Some(message_id) = event.announcement_message_id.as_deref() else {
        return Ok(());
    };
    let channel_id = event.announcement_channel_id.as_deref();
    if channel_id.is_some_and(|id| !id.is_empty()) && channel_id != previous_channel {
        if let Ok(moved_id) = post(db, guild_id, &event).await {
            Entity::update_many()
                .set(ActiveModel {
                    announcement_message_id: Set(Some(moved_id)),
                    updated_at: Set(now()),
                    ..Default::default()
                })
                .filter(Column::Id.eq(event_id))
                .exec(db)
                .await?;
            take_away(guild_id, previous_channel, Some(message_id)).await;
            return Ok(());
        }
        tracing::warn!(event_id, "annonce d'un événement non déplacée");
    }
    let Some(channel_id) = place(guild_id, previous_channel).await? else {
        return Ok(());
    };
    let message = message(db, guild_id, &event).await;
    match messages::edit(&channel_id, message_id, &message).await {
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Once the event changed: the event planned on Discord, then the announcement, which
/// leads to it. It is only waited for when the announcement moves, for a publication
/// that follows to find it.
pub(crate) async fn follow_change(
    engine: &AEngine,
    guild_id: &str,
    previous_channel: Option<String>,
    event: &Model,
) {
    let moves = previous_channel != event.announcement_channel_id;
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    let event_id = event.id.clone();
    let followed = tokio::spawn(async move {
        let db = &engine.db;
        if let Err(error) = planned_event::follow(db, &guild_id, &event_id, false).await {
            tracing::warn!(%error, %event_id, "événement planifié non mis à jour");
        }
        let refreshed = refresh(db, &guild_id, &event_id, previous_channel.as_deref()).await;
        if let Err(failure) = refreshed {
            tracing::warn!(?failure, %event_id, "annonce d'un événement non mise à jour");
        }
    });
    if moves {
        followed.await.ok();
    }
}
