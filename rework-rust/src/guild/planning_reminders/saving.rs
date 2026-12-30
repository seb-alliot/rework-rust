//! What a member does with their own reminders, from the dashboard or from Discord.
use runique::prelude::*;

use super::{repeat::Repeat, snooze::COPY};
use base_discord::{DiscordError, server_content::channels};
use entities_team::{
    staff_call as call, staff_meeting as meeting, staff_reminder as reminder, staff_task as task,
};
use guild_core::network::data_server;

/// How much of an identifier is shown to a member.
const SHOWN: usize = 6;

pub struct Asked<'a> {
    pub guild_id: &'a str,
    pub user_id: &'a str,
    /// `None` for a private message.
    pub channel_id: Option<&'a str>,
    pub message: &'a str,
    pub target_time: NaiveDateTime,
    pub repeat: Option<Repeat>,
    pub about: About<'a>,
}

/// What of the planning a reminder is about.
#[derive(Default)]
pub struct About<'a> {
    pub task_id: Option<&'a str>,
    pub call_id: Option<&'a str>,
    pub meeting_id: Option<&'a str>,
}

pub enum NotSaved {
    /// The channel isn't of the server.
    UnknownChannel,
    /// What it is about isn't in the planning of the server.
    UnknownInPlanning,
    Discord(DiscordError),
    Database(DbErr),
}

impl From<DiscordError> for NotSaved {
    fn from(error: DiscordError) -> Self {
        Self::Discord(error)
    }
}

impl From<DbErr> for NotSaved {
    fn from(error: DbErr) -> Self {
        Self::Database(error)
    }
}

/// The channel and what the reminder is about must be this server's: it would otherwise
/// post elsewhere, or copy there the title of a private meeting of another server.
pub async fn save(db: &ADb, asked: Asked<'_>) -> Result<reminder::Model, NotSaved> {
    if let Some(channel_id) = asked.channel_id
        && !channels::is_of_server(channel_id, asked.guild_id).await?
    {
        return Err(NotSaved::UnknownChannel);
    }
    let data_id = data_server(db, asked.guild_id).await;
    let about = asked.about;
    if !about.is_of(db, &data_id).await? {
        return Err(NotSaved::UnknownInPlanning);
    }
    let saved = reminder::ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(asked.user_id.to_string()),
        channel_id: Set(asked.channel_id.map(String::from)),
        message: Set(asked.message.to_string()),
        target_time: Set(asked.target_time),
        repeat: Set(asked.repeat.map(|repeat| repeat.name().to_string())),
        // The next ones are counted from the first.
        repeat_from: Set(asked.repeat.and(Some(asked.target_time))),
        task_id: Set(about.task_id.map(String::from)),
        call_id: Set(about.call_id.map(String::from)),
        meeting_id: Set(about.meeting_id.map(String::from)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(saved)
}

impl About<'_> {
    /// Whether all of them are of the server whose data is `data_id`.
    async fn is_of(&self, db: &ADb, data_id: &str) -> Result<bool, DbErr> {
        let task = async {
            let Some(id) = self.task_id else {
                return Ok(1);
            };
            search!(task::Entity => Id eq id, GuildId eq data_id)
                .count(db)
                .await
        };
        let call = async {
            let Some(id) = self.call_id else {
                return Ok(1);
            };
            search!(call::Entity => Id eq id, GuildId eq data_id)
                .count(db)
                .await
        };
        let meeting = async {
            let Some(id) = self.meeting_id else {
                return Ok(1);
            };
            search!(meeting::Entity => Id eq id, GuildId eq data_id)
                .count(db)
                .await
        };
        let (task, call, meeting) = tokio::try_join!(task, call, meeting)?;
        Ok(task > 0 && call > 0 && meeting > 0)
    }
}

/// The member's own on the server, not yet sent, the soonest first.
pub async fn waiting(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Vec<reminder::Model>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    search!(
        reminder::Entity =>
        GuildId eq data_id,
        UserId eq user_id,
        Fired eq false,
        asc TargetTime
    )
    .all(db)
    .await
}

/// One's own on the server only; `false` when there is no such one.
pub async fn remove(db: &ADb, guild_id: &str, user_id: &str, id: &str) -> Result<bool, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let removed = reminder::Entity::delete_many()
        .filter(reminder::Column::Id.eq(id))
        .filter(reminder::Column::GuildId.eq(data_id))
        .filter(reminder::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(removed.rows_affected > 0)
}

/// The end of the identifier, shown to the member; what was put off keeps its mark, which
/// tells it from the reminder that comes back.
pub fn short_id(id: &str) -> &str {
    let own = id.strip_suffix(COPY).unwrap_or(id);
    let start = own.len().saturating_sub(SHOWN);
    id.get(start..).unwrap_or(id)
}
