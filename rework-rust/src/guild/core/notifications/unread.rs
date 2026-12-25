//! What a member has left to read, for the bell over every page and their inbox.
use runique::{prelude::*, utils::aliases::ADb};

use entities_settings::notification::{Column, Entity};

/// How many notifications are left to read, by server.
pub async fn unread(db: &ADb, user_id: &str) -> Result<HashMap<String, i64>, DbErr> {
    let counts: Vec<(String, i64)> = Entity::find()
        .select_only()
        .column(Column::GuildId)
        .column_as(Column::Id.count(), "unread")
        .filter(Column::UserId.eq(user_id))
        .filter(Column::IsRead.eq(false))
        .filter(Column::ArchivedAt.is_null())
        .group_by(Column::GuildId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counts.into_iter().collect())
}
