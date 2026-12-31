//! The challenges under way, one a member: its code, its attempts and its end.
use runique::prelude::*;

use base_database::db::now;
use entities_protection::captcha_session::{ActiveModel, Column, Entity, Model};

pub const PENDING: &str = "PENDING";
/// Held without a challenge, until Shield comes back down.
pub const FROZEN: &str = "FROZEN";
pub const VERIFIED: &str = "VERIFIED";
pub const FAILED: &str = "FAILED";
pub const EXPIRED: &str = "EXPIRED";

pub const IMAGE: &str = "IMAGE";
pub const KEYPAD: &str = "KEYPAD";
pub const VOICE: &str = "VOICE";

/// One thing at a time about the captcha of a member.
pub fn turn_name(guild_id: &str, user_id: &str) -> String {
    format!("captcha:{guild_id}:{user_id}")
}

/// The challenge the member has to answer.
pub async fn pending_of(db: &ADb, guild_id: &str, user_id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity =>
        GuildId eq guild_id, UserId eq user_id, Status eq PENDING, desc CreatedAt)
    .first(db)
    .await
}

/// Whether the captcha still keeps the member behind its role.
pub async fn is_holding(db: &ADb, guild_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let held = search!(Entity =>
        GuildId eq guild_id, UserId eq user_id, Status in [PENDING, FROZEN], ExpiresAt gt now())
    .count(db)
    .await?;
    Ok(held > 0)
}

/// Changes a session still as it was read. `false` when it is over, or when another answer
/// came first.
pub async fn change(db: &ADb, read: &Model, changes: ActiveModel) -> Result<bool, DbErr> {
    let changed = Entity::update_many()
        .set(changes)
        .filter(Column::Id.eq(read.id.as_str()))
        .filter(Column::Status.eq(read.status.as_str()))
        .filter(Column::Attempts.eq(read.attempts))
        .filter(Column::Input.eq(read.input.as_str()))
        .exec(db)
        .await?;
    Ok(changed.rows_affected == 1)
}

/// [`change`] that ends the session.
pub async fn close(db: &ADb, read: &Model, status: &str) -> Result<bool, DbErr> {
    let closed = ActiveModel {
        status: Set(status.to_string()),
        ..<ActiveModel as Default>::default()
    };
    change(db, read, closed).await
}

/// Ends all those of the member that aren't over.
pub async fn close_all(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), DbErr> {
    let closed = ActiveModel {
        status: Set(EXPIRED.to_string()),
        ..<ActiveModel as Default>::default()
    };
    Entity::update_many()
        .set(closed)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .filter(Column::Status.is_in([PENDING, FROZEN]))
        .exec(db)
        .await?;
    Ok(())
}

/// Which message shows the challenge: one deleted while it is this one is posted again.
pub async fn set_message(
    db: &ADb,
    session_id: &str,
    message_id: Option<String>,
) -> Result<(), DbErr> {
    let shown = ActiveModel {
        message_id: Set(message_id),
        ..<ActiveModel as Default>::default()
    };
    Entity::update_many()
        .set(shown)
        .filter(Column::Id.eq(session_id))
        .exec(db)
        .await?;
    Ok(())
}
