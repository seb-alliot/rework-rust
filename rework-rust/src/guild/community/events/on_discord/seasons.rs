//! The advent calendar and the egg hunt: their opening, their ranking once over, and
//! the eggs still to be found.
use runique::{
    chrono::{NaiveTime, TimeDelta},
    prelude::*,
    translation::Lang,
};

use super::{OVER, embed, place, take_away};
use crate::seasonal_settings;
use base_database::db::now;
use base_discord::requests::messages::{
    self, Embed, Message,
    components::{Button, Component, Style},
};
use base_web::response::Failure;
use base_writing::{
    format::strings_in,
    sent_values::{date_in, text},
};
use entities_community_life::{
    event::{EventType, Model},
    event_egg as egg, event_participant as participant,
};
use guild_core::language::spoken_on;

pub const ADVENT: u32 = 0xC0_39_2B;
pub const EGGS: u32 = 0xF4_C5_42;
/// How many the ranking names.
const NAMED: u64 = 10;

/// The seasons say their own dates: nothing at the foot of the message.
pub fn undated(title: &str, description: Option<String>, color: u32) -> Embed {
    Embed {
        timestamp: String::new(),
        ..embed(title, description, color)
    }
}

/// A day as Discord writes it, at noon: the same one in every zone of Europe.
pub fn shown_day(day: NaiveDate) -> String {
    let noon = NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default();
    format!("<t:{}:D>", day.and_time(noon).and_utc().timestamp())
}

/// What the staff wrote, then what the bot says.
fn description(event: &Model, said: String) -> String {
    let own = event.description.as_deref().map(str::trim);
    match own.filter(|own| !own.is_empty()) {
        Some(own) => format!("{own}\n\n{said}"),
        None => said,
    }
}

fn calendar(event: &Model, lang: Lang) -> Message {
    let settings = seasonal_settings::advent(event.config.as_ref());
    let first = text(settings.get("startDate"));
    let first = first.parse::<NaiveDate>().unwrap_or_default();
    let days = settings["days"].as_i64().unwrap_or(1);
    let last = first + TimeDelta::days(days - 1);
    let said = lang
        .get("bot.season_advent_desc")
        .replace("{start}", &shown_day(first))
        .replace("{end}", &shown_day(last));
    let shown = undated(
        &format!("🎄 {}", event.title),
        Some(description(event, said)),
        ADVENT,
    );
    let label = lang.get("bot.season_advent_button");
    let button = Button::new(Style::Success, format!("season_advent:{}", event.id), label);
    let buttons = Component::buttons(vec![button.with_emoji("🎁")]);
    Message::embed(shown).with_components(vec![buttons])
}

/// Posts the event; gives its message, which a hunt does without.
pub(crate) async fn open(
    db: &ADb,
    guild_id: &str,
    event: &Model,
) -> Result<Option<String>, Failure> {
    let lang = spoken_on(db, guild_id).await;
    if event.kind == EventType::Advent {
        let channel_id = place(guild_id, event.channel_id.as_deref()).await?;
        let channel_id = channel_id.ok_or_else(|| Failure::wrong("api.event_calendar_place"))?;
        return Ok(Some(
            messages::post(&channel_id, &calendar(event, lang)).await?,
        ));
    }

    let settings = seasonal_settings::egg_hunt(event.config.as_ref());
    let hidden_in: Vec<String> = strings_in(&settings["channelIds"])
        .map(|id| format!("<#{id}>"))
        .collect();
    if hidden_in.is_empty() {
        return Err(Failure::wrong("api.event_eggs_place"));
    }
    // Without a channel to say it, the eggs come unannounced.
    let Some(channel_id) = place(guild_id, event.channel_id.as_deref()).await? else {
        return Ok(None);
    };
    let moment = |name: &str| {
        let date = date_in(text(settings.get(name))).unwrap_or_default();
        format!("<t:{}:f>", date.and_utc().timestamp())
    };
    let said = lang
        .get("bot.season_hunt_desc")
        .replace("{channels}", &hidden_in.join(", "))
        .replace("{start}", &moment("startAt"))
        .replace("{end}", &moment("endAt"));
    let shown = undated(
        &format!("🐣 {}", event.title),
        Some(description(event, said)),
        EGGS,
    );
    Ok(Some(
        messages::post(&channel_id, &Message::embed(shown)).await?,
    ))
}

/// Takes the eggs nobody found out of their channels.
pub(crate) async fn take_eggs(db: &ADb, guild_id: &str, event_id: &str) -> Result<(), DbErr> {
    let left = search!(egg::Entity => EventId eq event_id, ClosedAt isnull)
        .all(db)
        .await?;
    // Closed first: nobody finds an egg that goes.
    egg::Entity::update_many()
        .set(egg::ActiveModel {
            closed_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(egg::Column::EventId.eq(event_id))
        .filter(egg::Column::ClosedAt.is_null())
        .exec(db)
        .await?;
    for egg in &left {
        take_away(guild_id, Some(&egg.channel_id), egg.message_id.as_deref()).await;
    }
    Ok(())
}

/// Writes the ranking over the message of an event that is over. Discord refusing it
/// doesn't keep the event open.
pub(crate) async fn close(db: &ADb, guild_id: &str, event: &Model) -> Result<(), DbErr> {
    if event.kind == EventType::EggHunt {
        take_eggs(db, guild_id, &event.id).await?;
    }
    let first = search!(participant::Entity => EventId eq event.id.as_str(),
        desc Score, asc LastSolveAt)
    .limit(NAMED)
    .all(db)
    .await?;
    let lang = spoken_on(db, guild_id).await;
    let line = lang.get(if event.kind == EventType::Advent {
        "bot.season_results_line_advent"
    } else {
        "bot.season_results_line_eggs"
    });
    let lines: Vec<String> = first
        .iter()
        .zip(1..)
        .map(|(player, rank): (_, usize)| {
            line.replace("{rank}", &rank.to_string())
                .replace("{user}", &format!("<@{}>", player.user_id))
                .replace("{count}", &player.score.to_string())
        })
        .collect();
    let said = if lines.is_empty() {
        lang.get("bot.season_results_none").into_owned()
    } else {
        lines.join("\n")
    };
    let title = lang
        .get("bot.season_results_title")
        .replace("{title}", &event.title);
    let message = Message::embed(undated(&title, Some(said), OVER)).with_components(Vec::new());
    let written = async {
        match place(guild_id, event.channel_id.as_deref()).await? {
            Some(channel_id) => {
                let message_id = event.message_id.as_deref();
                messages::edit_or_post(&channel_id, message_id, &message).await?;
                Ok(())
            }
            None => Ok::<(), base_discord::DiscordError>(()),
        }
    };
    if let Err(error) = written.await {
        tracing::warn!(%error, guild_id, "classement d'un événement non publié");
    }
    Ok(())
}
