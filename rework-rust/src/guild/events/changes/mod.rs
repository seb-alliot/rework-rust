//! `PATCH /events/{event_id}`: the settings of an event, with the questions of a quiz
//! or the challenges of a flag hunt. Only what is sent changes.
mod contents_sent;

use runique::sea_orm::{ActiveValue, TransactionTrait};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::{
    EventInPath, bad_request,
    creation::{check_channels, check_form},
    data_of, dates, event_not_found,
    on_discord::announcement,
    own_event, seasonal_settings, tell_change,
};
use base_database::{
    db::{now, set_if_sent},
    whole_row::whole_row,
};
use base_discord::server_content::channels;
use base_web::{
    request::JsonBody,
    response::{Failure, refused_by_rule},
};
use base_writing::{format::strings_in, sent_values::date_in};
use entities_community_life::{
    event::{self, EventType, Model},
    event_ctf_challenge as challenge, event_quiz_question as question,
};
use guild_core::access::InGuild;

const PENDING: &str = "PENDING";

fn unreadable() -> Failure {
    bad_request("api.payload_invalid")
}

/// A text, `None` for `null`.
fn text_or_none(sent: &Value) -> Result<Option<String>, Failure> {
    match sent {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone())),
        _ => Err(unreadable()),
    }
}

/// An identifier, `None` for `null` and for an empty one.
fn id_or_none(sent: &Value) -> Result<Option<String>, Failure> {
    Ok(text_or_none(sent)?.filter(|id| !id.is_empty()))
}

/// The page sends the number of members as a number.
fn trigger_value(sent: &Value) -> Result<Option<String>, Failure> {
    match sent {
        Value::Number(number) => Ok(Some(number.to_string())),
        sent => text_or_none(sent),
    }
}

/// The settings as the event reads them again, their channels being of the server.
async fn config_of(
    guild_id: &str,
    kind: &EventType,
    sent: &Value,
) -> Result<Option<Value>, Failure> {
    let config = match kind {
        EventType::Advent => seasonal_settings::advent(Some(sent)),
        EventType::EggHunt => {
            let config = seasonal_settings::egg_hunt(Some(sent));
            for id in strings_in(&config["channelIds"]) {
                if !channels::is_of_server(id, guild_id).await? {
                    return Err(bad_request("api.event_channel_not_found"));
                }
            }
            config
        }
        _ => sent.clone(),
    };
    Ok(Some(config).filter(|config| !config.is_null()))
}

/// The columns sent, whatever the event holds.
async fn columns_sent(
    guild_id: &str,
    event: &Model,
    sent: &Value,
) -> Result<event::ActiveModel, Failure> {
    let config = match sent.get("config") {
        Some(config) => Set(config_of(guild_id, &event.kind, config).await?),
        None => NotSet,
    };
    let title = |sent: &Value| sent.as_str().map(str::to_string).ok_or_else(unreadable);
    Ok(event::ActiveModel {
        title: set_if_sent(sent, "title", title)?,
        description: set_if_sent(sent, "description", text_or_none)?,
        channel_id: set_if_sent(sent, "channelId", id_or_none)?,
        announcement_channel_id: set_if_sent(sent, "announcementChannelId", id_or_none)?,
        form_id: set_if_sent(sent, "formId", id_or_none)?,
        trigger_type: set_if_sent(sent, "triggerType", id_or_none)?,
        trigger_value: set_if_sent(sent, "triggerValue", trigger_value)?,
        config,
        ..Default::default()
    })
}

fn is_new<T: PartialEq + Into<runique::sea_orm::Value>>(
    sent: &ActiveValue<T>,
    current: &T,
) -> bool {
    matches!(sent, ActiveValue::Set(sent) if sent != current)
}

/// Whether two dates are the same instant, however each is written.
fn is_same_date(sent: Option<&str>, current: Option<&str>) -> bool {
    let instants = (sent.and_then(date_in), current.and_then(date_in));
    sent == current || matches!(instants, (Some(sent), Some(current)) if sent == current)
}

/// Another trigger is waited for again, and those who signed up are told of another date.
fn with_new_trigger(mut row: event::ActiveModel, current: &Model) -> event::ActiveModel {
    if is_new(&row.trigger_type, &current.trigger_type)
        || is_new(&row.trigger_value, &current.trigger_value)
    {
        row.trigger_status = Set(PENDING.to_string());
    }
    if let ActiveValue::Set(sent) = &row.trigger_value
        && !is_same_date(sent.as_deref(), current.trigger_value.as_deref())
    {
        row.reminder_sent_at = Set(None);
    }
    row
}

/// Saves the event and what it asks, all or nothing; gives it as it was and as it is.
async fn write(
    db: &ADb,
    event_id: &str,
    row: event::ActiveModel,
    sent: &Value,
) -> Result<(Model, Model), Failure> {
    let transaction = db.begin().await?;
    // Held: it doesn't start while its questions are replaced.
    let before = event::Entity::find_by_id(event_id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .one(&transaction)
        .await?
        .ok_or_else(event_not_found)?;
    let row = event::ActiveModel {
        id: ActiveValue::Unchanged(event_id.to_string()),
        updated_at: Set(now()),
        ..with_new_trigger(row, &before)
    };
    let after = row.update(&transaction).await.map_err(refused_by_rule)?;
    contents_sent::write(&transaction, &before, sent).await?;
    transaction.commit().await?;
    Ok((before, after))
}

pub async fn save(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    let event = own_event(db, &member, &event_id).await?;
    if !sent.is_object() {
        return Err(unreadable());
    }
    check_channels(guild_id, &sent).await?;
    let row = columns_sent(guild_id, &event, &sent).await?;
    dates::check(&event.kind, &row, Some(&event))?;
    check_form(db, &data_of(db, &member).await?, &row).await?;

    let (before, event) = write(db, &event_id, row, &sent).await?;
    tell_change(&engine, guild_id).await;
    announcement::follow_change(&engine, guild_id, before.announcement_channel_id, &event).await;

    let id = event_id.as_str();
    let questions = search!(question::Entity => EventId eq id, asc SortOrder).all(db);
    let challenges = search!(challenge::Entity => EventId eq id, asc SortOrder).all(db);
    let (questions, challenges) = tokio::try_join!(questions, challenges)?;
    let mut shown = whole_row(&event);
    shown["questions"] = questions.iter().map(whole_row).collect();
    shown["ctfChallenges"] = challenges.iter().map(whole_row).collect();
    Ok(Json(json!({ "event": shown })).into_response())
}
