//! The first three members of the server: those of the month, and by experience.
// Bot: workflow/rankings.ts.
use runique::chrono::{Datelike, NaiveTime};
use runique::prelude::*;

use crate::effects::Around;
use base_database::{data_server::data_server_of, db::now};
use base_writing::format::grouped_number;
use entities_measures::member_daily_stat;
use entities_progression::{member_level, reputation_vote};
use guild_workflows::effects::Rankings;

const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];

/// How many are read, one by medal.
const SHOWN: u64 = 3;

/// A month starts in UTC, as the days the counters are kept by.
pub async fn rankings(around: &Around<'_>) -> Result<Rankings, DbErr> {
    let db = &around.engine.db;
    let today = now().date();
    let first_day = today.with_day(1).unwrap_or(today);
    let since = first_day.format("%Y-%m-%d").to_string();

    let thanks = search!(reputation_vote::Entity =>
        GuildId eq around.data_id, CreatedAt gte first_day.and_time(NaiveTime::MIN))
    .into_select()
    .select_only()
    .column(reputation_vote::Column::ReceiverId)
    .column_as(reputation_vote::Column::Value.sum(), "total")
    .group_by(reputation_vote::Column::ReceiverId)
    .order_by_desc(reputation_vote::Column::Value.sum())
    .limit(SHOWN)
    .into_tuple::<(String, Option<i64>)>()
    .all(db);
    let xp = async {
        let data_id = data_server_of(db, around.here, member_level::Entity).await;
        search!(member_level::Entity => GuildId eq data_id.as_str(), desc Xp)
            .into_select()
            .select_only()
            .columns([member_level::Column::UserId, member_level::Column::Xp])
            .limit(SHOWN)
            .into_tuple::<(String, i32)>()
            .all(db)
            .await
    };
    let (messages, voice, thanks, xp) = tokio::try_join!(
        most_active(
            db,
            around.here,
            &since,
            member_daily_stat::Column::MessagesCount
        ),
        most_active(
            db,
            around.here,
            &since,
            member_daily_stat::Column::VoiceMinutes
        ),
        thanks,
        xp,
    )?;
    let xp = xp.into_iter().map(|(id, xp)| (id, Some(i64::from(xp))));
    Ok(Rankings {
        messages_of_month: podium(messages, "messages"),
        voice_of_month: podium(voice, "min"),
        thanks_of_month: podium(thanks, "remerciements"),
        xp: podium(xp, "XP"),
    })
}

/// Those with the most of what is `counted` since the day `since`. The counters stay with
/// their own server, even inside a network.
async fn most_active(
    db: &ADb,
    here: &str,
    since: &str,
    counted: member_daily_stat::Column,
) -> Result<Vec<(String, Option<i64>)>, DbErr> {
    search!(member_daily_stat::Entity => GuildId eq here, DateKey gte since)
        .into_select()
        .select_only()
        .column(member_daily_stat::Column::UserId)
        .column_as(counted.sum(), "total")
        .group_by(member_daily_stat::Column::UserId)
        .order_by_desc(counted.sum())
        .limit(SHOWN)
        .into_tuple()
        .all(db)
        .await
}

/// A line by member, `🥇 <@id> · 1 204 messages`; empty when nobody has any.
fn podium(ranked: impl IntoIterator<Item = (String, Option<i64>)>, unit: &str) -> String {
    let ranked = ranked.into_iter().filter_map(|(user_id, total)| {
        let total = total.filter(|total| *total > 0)?;
        Some((user_id, grouped_number(total, "fr")))
    });
    let lines = MEDALS.iter().zip(ranked);
    let lines =
        lines.map(|(medal, (user_id, total))| format!("{medal} <@{user_id}> · {total} {unit}"));
    lines.collect::<Vec<_>>().join("\n")
}
