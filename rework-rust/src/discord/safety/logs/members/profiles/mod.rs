//! What is kept of each member of a server (`memberCaseService.ts`, `upsertMemberProfile`):
//! who they are, and how much they talk. In a network, the profiles are those of its main
//! server.
mod history;
pub mod messages;
mod shared;

use runique::{
    prelude::*,
    sea_orm::{ActiveValue, Iterable},
};
use sea_query::OnConflict;

use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::{now, set_if_present};
use base_discord::server_content::server::{Member, User};
use base_discord_people::identities::avatar_of;
use base_writing::{format::created_at_of_id, sent_values::date_in};
use discord_shared::server::counts::adding_up::sum;
use entities_servers::member_profile::{Column, Entity};
use guild_core::network::data_server;

pub use self::{history::note_tag, shared::take_from_elsewhere};
pub use entities_servers::member_profile::ActiveModel;

/// The size the pictures are kept in.
const PICTURE: u16 = 256;
const SECONDS_PER_HOUR: f64 = 3600.0;

/// What is added to the counts of a member.
#[derive(Clone, Copy, Default)]
pub struct Added {
    pub messages: i32,
    pub voice_sessions: i32,
    pub voice_seconds: i32,
}

/// A value nobody knows leaves the one already there.
fn if_known<T>(value: Option<T>) -> ActiveValue<Option<T>>
where
    Option<T>: Into<runique::sea_orm::Value>,
{
    set_if_present(value.map(Some))
}

/// The account alone: neither their name nor their picture on the server.
pub fn of_account(user: &User) -> ActiveModel {
    ActiveModel {
        user_id: Set(user.id.clone()),
        user_tag: Set(Some(user.tag())),
        username: Set(Some(user.username.clone())),
        global_name: if_known(user.global_name.clone()),
        accent_color: if_known(user.accent_color),
        is_bot: Set(user.bot),
        account_created_at: if_known(created_at_of_id(&user.id)),
        ..Default::default()
    }
}

pub fn of_member(guild_id: &str, member: &Member) -> ActiveModel {
    ActiveModel {
        display_name: Set(Some(member.shown_name().to_string())),
        avatar_url: if_known(avatar_of(guild_id, member, PICTURE)),
        ..of_account(&member.user)
    }
}

/// A member who is on the server.
fn of_present(guild_id: &str, member: &Member) -> ActiveModel {
    let joined_at = member.joined_at.as_deref().and_then(date_in);
    let roles = member.role_ids().map(str::to_string);
    ActiveModel {
        guild_joined_at: if_known(joined_at),
        guild_left_at: Set(None),
        roles_snapshot: Set(Some(roles.collect())),
        ..of_member(guild_id, member)
    }
}

/// A member who was changed: all Discord says of them, but for the tag they show.
pub async fn save_changed(db: &ADb, guild_id: &str, member: &Member) -> Result<(), DbErr> {
    let row = of_present(guild_id, member);
    save(db, guild_id, row, Added::default()).await
}

/// A member who arrives, with all Discord says of them.
pub async fn save_present(db: &ADb, guild_id: &str, member: &Member) -> Result<(), DbErr> {
    let (tag_of, tag, badge) = match member.user.server_tag() {
        Some((server, tag, badge)) => (Some(server), Some(tag), badge),
        None => (None, None, None),
    };
    let row = ActiveModel {
        primary_guild_id: Set(tag_of.map(str::to_string)),
        primary_guild_tag: Set(tag.map(str::to_string)),
        primary_guild_badge: Set(badge.map(str::to_string)),
        primary_guild_updated_at: Set(Some(now())),
        ..of_present(guild_id, member)
    };
    save(db, guild_id, row, Added::default()).await
}

/// Writes the columns `row` sets, on the profile already there or on a new one, and what
/// they replace in the history.
pub async fn save(db: &ADb, guild_id: &str, row: ActiveModel, added: Added) -> Result<(), DbErr> {
    let data_id = data_server(db, guild_id).await;
    let user_id = row.user_id.clone().take().unwrap_or_default();
    let before = history::known(db, &data_id, &user_id).await?;
    let row = ActiveModel {
        guild_id: Set(data_id.clone()),
        last_seen_at: Set(now()),
        updated_at: Set(now()),
        ..row
    };
    let after = row.clone();
    let (messages, voice_seconds) = write(db, row, added).await?;
    tell_counted(guild_id, &user_id, added, messages, voice_seconds);
    if let Some(before) = before
        && let Err(error) = history::note(db, before, &after, (&data_id, &user_id)).await
    {
        tracing::warn!(%error, guild_id, user_id, "historique du membre non enregistré");
    }
    Ok(())
}

/// In a single statement; gives the messages and the seconds in voice then counted.
async fn write(db: &ADb, mut row: ActiveModel, added: Added) -> Result<(i32, i32), DbErr> {
    let is_key = |column: &Column| matches!(column, Column::GuildId | Column::UserId);
    let written = Column::iter().filter(|column| !is_key(column) && row.get(*column).is_set());
    let written: Vec<Column> = written.collect();
    let mut on_conflict = OnConflict::columns([Column::GuildId, Column::UserId]);
    on_conflict.update_columns(written);

    row.id = Set(Uuid::now_v7().to_string());
    if added.messages > 0 {
        row.message_count = Set(added.messages);
        on_conflict.value(Column::MessageCount, sum(Column::MessageCount));
    }
    if added.voice_sessions > 0 {
        row.voice_session_count = Set(added.voice_sessions);
        on_conflict.value(Column::VoiceSessionCount, sum(Column::VoiceSessionCount));
    }
    if added.voice_seconds > 0 {
        row.voice_time_seconds = Set(added.voice_seconds);
        on_conflict.value(Column::VoiceTimeSeconds, sum(Column::VoiceTimeSeconds));
    }
    let saved = Entity::insert(row)
        .on_conflict(on_conflict)
        .exec_with_returning(db)
        .await?;
    Ok((saved.message_count, saved.voice_time_seconds))
}

/// Before and after: the automations wait for a number of messages, or of hours in voice,
/// to be passed.
fn tell_counted(guild_id: &str, user_id: &str, added: Added, messages: i32, voice_seconds: i32) {
    if added.messages > 0 {
        let counted = BusinessEvent::MemberMessagesCounted {
            user_id: user_id.to_string(),
            before: i64::from(messages - added.messages),
            after: i64::from(messages),
        };
        announce(guild_id, &counted);
    }
    if added.voice_seconds > 0 {
        let hours = |seconds: i32| f64::from(seconds) / SECONDS_PER_HOUR;
        let counted = BusinessEvent::MemberVoiceCounted {
            user_id: user_id.to_string(),
            before: hours(voice_seconds - added.voice_seconds),
            after: hours(voice_seconds),
        };
        announce(guild_id, &counted);
    }
}
