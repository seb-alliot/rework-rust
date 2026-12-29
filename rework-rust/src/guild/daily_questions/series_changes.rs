//! `/daily-questions` and `/daily-questions/{series_id}`: a series is added, changed or
//! removed, with its questions and their answers.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    sea_orm::ActiveValue::Unchanged,
    utils::aliases::ADb,
};

use super::{EVENTS, SavedRow, note, refused, series_of, unknown_series};
use crate::formulaires::{NUMBERS, SeriesDetails};
use base_database::db::now;
use base_discord::server_content::server::{self, kind};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::date_in;
use entities_community_life::daily_question_series::{ActiveModel, Column, Entity};
use form_shared::{save_in_row, sent_columns::checked, why_refused};
use guild_core::{access::InGuild, features::sections::Sections};

const MOST_SERIES: u64 = 10;

const ADDED: &str = "Série de questions créée";
const CHANGED: &str = "Série de questions modifiée";
const REMOVED: &str = "Série de questions supprimée";

#[derive(Deserialize)]
pub struct SeriesInPath {
    pub series_id: String,
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

/// Refuses a channel the bot can't post a question in.
async fn check_channel(guild_id: &str, channel_id: &str) -> Result<(), Failure> {
    let server = server::server(guild_id).await?;
    let channel = (*server)
        .as_ref()
        .and_then(|server| server.channel(channel_id));
    if channel.is_some_and(|channel| matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT)) {
        Ok(())
    } else {
        Err(bad_request("api.qotd_channel_unknown"))
    }
}

async fn check_has_room(db: &ADb, guild_id: &str) -> Result<(), Failure> {
    let saved = search!(Entity => GuildId eq guild_id).count(db).await?;
    if saved >= MOST_SERIES {
        return Err(bad_request("api.qotd_too_many_series"));
    }
    Ok(())
}

/// The columns `sent` gives: what isn't sent stays as it is.
fn read_series(sent: &Value) -> Result<ActiveModel, Failure> {
    let invalid = || bad_request("api.qotd_payload_invalid");
    if !sent.is_object() {
        return Err(invalid());
    }
    let mut row = <ActiveModel as Default>::default();
    if let Some(name) = sent.get("name") {
        let name = SeriesDetails::kept_name(name.as_str().unwrap_or_default());
        row.name = Set(name.ok_or_else(|| bad_request(SeriesDetails::NAME_INVALID))?);
    }
    if let Some(channel_id) = sent.get("channelId") {
        let channel_id = channel_id.as_str();
        let channel_id = channel_id.ok_or_else(|| bad_request("api.qotd_channel_unknown"))?;
        row.channel_id = Set(channel_id.to_string());
    }
    if let Some(is_on) = sent.get("enabled") {
        row.enabled = Set(is_on.as_bool().ok_or_else(invalid)?);
    }
    if let Some(is_on) = sent.get("allowMemberSubmissions") {
        row.allow_member_submissions = Set(is_on.as_bool().ok_or_else(invalid)?);
    }
    for (column, name, limits) in NUMBERS {
        let Some(number) = sent.get(name) else {
            continue;
        };
        let number = number
            .as_i64()
            .and_then(|number| i32::try_from(number).ok());
        let number = number
            .filter(|number| limits.contains(number))
            .ok_or_else(|| bad_request(SeriesDetails::OUT_OF_RANGE))?;
        row.set(column, number.into());
    }
    if let Some(date) = sent.get("nextRunAt") {
        let date = date.as_str().and_then(date_in);
        row.next_run_at = Set(date.ok_or_else(|| bad_request(SeriesDetails::DATE_INVALID))?);
    }
    Ok(row)
}

/// Saves the series `sent` from the page: the series `series_id`, or a new one without.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    series_id: Option<&str>,
    mut sent: SeriesDetails,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, member, EVENTS).await?;
    match series_id {
        Some(id) => {
            series_of(db, guild_id, id).await?;
            save_in_row(sent.forms_mut(), SeriesDetails::NAME, "id", id);
        }
        None => {
            // Not a field: the member can't send it.
            sent.add_value("guild_id", guild_id);
        }
    }
    let form = checked(sent, request).await?;
    check_channel(guild_id, &form.channel_id()).await?;
    if series_id.is_none() {
        check_has_room(db, guild_id).await?;
    }
    let name = form.name();
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    let action = if series_id.is_some() { CHANGED } else { ADDED };
    note(db, member, action, &name).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, EVENTS).await?;
    let mut row = read_series(&sent)?;
    let (Some(name), Some(channel_id)) = (
        row.name.try_as_ref().cloned(),
        row.channel_id.try_as_ref().cloned(),
    ) else {
        return Err(bad_request("api.qotd_name_and_channel_needed"));
    };
    check_channel(guild_id, &channel_id).await?;
    check_has_room(db, guild_id).await?;
    row.guild_id = Set(guild_id.to_string());
    if row.next_run_at.is_not_set() {
        row.next_run_at = Set(now());
    }
    let saved = row.insert(db).await?;
    note(db, &member, ADDED, &name).await;
    let id = saved.id.to_string();
    Ok((StatusCode::CREATED, Json(SavedRow { id })).into_response())
}

pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SeriesInPath { series_id }): Path<SeriesInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, EVENTS).await?;
    let mut changes = read_series(&sent)?;
    if let Some(channel_id) = changes.channel_id.try_as_ref() {
        check_channel(guild_id, channel_id).await?;
    }
    let known = series_of(db, guild_id, &series_id).await?;
    let name = changes.name.try_as_ref().unwrap_or(&series_id).clone();
    changes.id = Unchanged(known.id);
    changes.update(db).await?;
    note(db, &member, CHANGED, &name).await;
    Ok(Json(SavedRow { id: series_id }).into_response())
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SeriesInPath { series_id }): Path<SeriesInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, EVENTS).await?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(&series_id))
        .filter(Column::GuildId.eq(&member.guild_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(unknown_series());
    }
    note(db, &member, REMOVED, &series_id).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}
