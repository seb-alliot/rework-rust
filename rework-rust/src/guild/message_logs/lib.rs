//! `/api/dashboard/guilds/{guild_id}/message-logs`: the messages the bot
//! recorded on the server, and what it records.
pub mod formulaires;
mod recording;
mod routes;
mod search;

pub use routes::routes;
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

pub use self::{
    recording::{record, remember_deleted, save_sent, save_settings as configure, state},
    search::{Search, channels, find_messages, found, found_channels},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use entities_measures::message_log::{Column, Entity};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
};

/// The module they belong to, and its section.
const LOGS: &str = "logs";

/// Refuses a member the section is closed to.
pub async fn check_read(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    if Sections::of(db, member, LOGS).await?.rights(LOGS).can_view {
        Ok(())
    } else {
        Err(sections::closed(LOGS))
    }
}

/// `GET /message-logs/search`
pub async fn read_found(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(search): Query<Search>,
) -> Result<Response, Failure> {
    check_read(&engine.db, &member).await?;
    Ok(Json(found(&engine.db, &member.guild_id, &search).await?).into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostedBy {
    #[serde(default)]
    author_id: String,
}

/// `GET /message-logs/channels`: those with a recorded message, or with one of
/// the member `authorId`.
pub async fn read_channels(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(PostedBy { author_id }): Query<PostedBy>,
) -> Result<Response, Failure> {
    check_read(&engine.db, &member).await?;
    Ok(Json(found_channels(&engine.db, &member.guild_id, author_id.trim()).await?).into_response())
}

/// `GET /message-logs/stats`
pub async fn read_state(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    check_read(&engine.db, &member).await?;
    Ok(Json(state(&engine.db, &member.guild_id).await?).into_response())
}

/// The messages to delete: those of a channel, those sent before a date, or
/// both.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Removed {
    channel_id: String,
    before: String,
}

/// `DELETE /message-logs?channelId=&before=`
pub async fn remove_many(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(removed): Query<Removed>,
) -> Result<Response, Failure> {
    check_write(&engine.db, &member, "api.messages_delete_admins_only").await?;
    let deleted = remove_matching(&engine.db, &member.guild_id, &removed).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true, "deleted": deleted? })).into_response())
}

async fn remove_matching(db: &ADb, guild_id: &str, removed: &Removed) -> Result<u64, Failure> {
    let invalid = |why| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    let channel_id = removed.channel_id.trim();
    if channel_id.is_empty() && removed.before.is_empty() {
        return Err(invalid("api.messages_filter_missing"));
    }
    let mut messages = Entity::delete_many().filter(Column::GuildId.eq(guild_id));
    if !channel_id.is_empty() {
        messages = messages.filter(Column::ChannelId.eq(channel_id));
    }
    if !removed.before.is_empty() {
        // The bot drops a date it can't read, and deletes every message left:
        // here nothing is deleted.
        let Some(before) = date_in(removed.before.trim()) else {
            return Err(invalid("api.messages_date_invalid"));
        };
        messages = messages.filter(Column::CreatedAt.lt(before));
    }
    Ok(messages.exec(db).await?.rows_affected)
}

#[derive(Deserialize)]
pub struct MessageInPath {
    message_log_id: String,
}

/// `DELETE /message-logs/{message_log_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MessageInPath { message_log_id }): Path<MessageInPath>,
) -> Result<Response, Failure> {
    delete(&engine, &member, &message_log_id).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Deletes the recorded message `id`.
pub async fn delete(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    check_write(&engine.db, member, "api.messages_delete_admins_only").await?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .exec(&engine.db)
        .await;
    forget_server_at_once(engine, &member.guild_id).await;
    if removed?.rows_affected == 0 {
        return Err(Failure::refused(
            StatusCode::NOT_FOUND,
            &t("api.message_not_found"),
        ));
    }
    Ok(())
}

/// Refuses a member who can't change what is recorded.
pub async fn check_settings(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    check_write(db, member, "api.messages_config_admins_only").await
}

/// Only an administrator writes here, whatever the section's rules: the others
/// are told `why`.
async fn check_write(db: &ADb, member: &InGuild, why: &str) -> Result<(), Failure> {
    Sections::of(db, member, LOGS).await?;
    if member.access.can_manage_settings() {
        Ok(())
    } else {
        Err(Failure::refused(StatusCode::FORBIDDEN, &t(why)))
    }
}
