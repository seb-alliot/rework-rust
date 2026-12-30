//! Who is the most often on the starboard, and what a member did there. The messages the
//! staff took off don't count.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::board_copy::address;
use base_database::db::now;
use entities_progression::starboard_entry::{Column, Entity};

const MOST_AUTHORS: u64 = 10;

/// The first authors over the last `days`, or since ever: who, how many messages, and
/// their best score, which decides between equals.
pub async fn top_authors(
    db: &ADb,
    guild_id: &str,
    days: Option<i64>,
) -> Result<Vec<(String, i64, i32)>, DbErr> {
    let mut shown = search!(Entity => GuildId eq guild_id, BlockedAt isnull)
        .into_select()
        .select_only()
        .column(Column::AuthorId)
        .column_as(Column::Id.count(), "messages")
        .column_as(Column::PeakScore.max(), "best");
    if let Some(days) = days {
        shown = shown.filter(Column::CreatedAt.gte(now() - TimeDelta::days(days)));
    }
    shown
        .group_by(Column::AuthorId)
        .order_by_desc(Column::Id.count())
        .order_by_desc(Column::PeakScore.max())
        .limit(MOST_AUTHORS)
        .into_tuple()
        .all(db)
        .await
}

pub struct Summary {
    pub messages: i64,
    pub best_score: i32,
    /// When the last one was shown, and where it is.
    pub last: Option<(NaiveDateTime, String)>,
}

/// What the member did since ever.
pub async fn of_member(db: &ADb, guild_id: &str, user_id: &str) -> Result<Summary, DbErr> {
    let shown = || {
        search!(Entity => GuildId eq guild_id, AuthorId eq user_id, BlockedAt isnull)
            .into_select()
            .select_only()
    };
    let figures = shown()
        .column_as(Column::Id.count(), "messages")
        .column_as(Column::PeakScore.max(), "best")
        .into_tuple::<(i64, Option<i32>)>()
        .one(db);
    let last = shown()
        .columns([Column::CreatedAt, Column::ChannelId, Column::MessageId])
        .order_by_desc(Column::CreatedAt)
        .into_tuple::<(NaiveDateTime, String, String)>()
        .one(db);
    let (figures, last) = tokio::try_join!(figures, last)?;
    let (messages, best) = figures.unwrap_or_default();
    Ok(Summary {
        messages,
        best_score: best.unwrap_or_default(),
        last: last.map(|(shown_at, channel_id, message_id)| {
            (shown_at, address(guild_id, &channel_id, &message_id))
        }),
    })
}
