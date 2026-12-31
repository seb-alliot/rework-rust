//! `/stats`: what a member did over a period, in one picture.
use runique::prelude::*;

use super::{days_asked, first_day, not_drawn, refuse_outside_servers, shown_picture};
use base_bot::told::analytics::{MemberDay, MemberFigures, MemberStats, member_stats_picture};
use discord_shared::{checks::failures::Failed, language::said_with, sending::calls::CommandCall};
use entities_measures::member_daily_stat as day;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse_outside_servers(call, "b2_guild_only_short").await;
    };
    call.answer_later().await?;

    let target = call.member("membre");
    let user = target.map_or(&call.user, |target| target.user);
    let days = days_asked(call);
    let daily = daily(&call.engine.db, guild_id, &user.id.to_string(), days).await?;
    let asked = MemberStats {
        guild_id,
        username: &user.name,
        period_days: days,
        stats: MemberFigures {
            total_messages: daily.iter().map(|day| i64::from(day.messages)).sum(),
            total_voice: daily.iter().map(|day| i64::from(day.voice)).sum(),
            active_days: daily.len(),
            peak_day_messages: daily.iter().map(|day| day.messages).max().unwrap_or(0),
        },
        daily,
        locale: call.lang.code(),
    };
    let drawn = member_stats_picture(&asked).await;
    let picture = drawn.map_err(|error| not_drawn(&error))?;
    let footer = said_with(call.lang, "b2_stats_footer", &[("user", &call.user.name)]);
    call.edit_answer(&shown_picture("stats.png", picture, format!("-# {footer}")))
        .await
}

/// The days the member did something, the oldest first.
async fn daily(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    days: i64,
) -> Result<Vec<MemberDay>, DbErr> {
    let found = search!(day::Entity =>
        GuildId eq guild_id, UserId eq user_id, DateKey gte first_day(days), asc DateKey)
    .into_select()
    .select_only()
    .columns([
        day::Column::DateKey,
        day::Column::MessagesCount,
        day::Column::VoiceMinutes,
    ])
    .into_tuple::<(String, i32, i32)>()
    .all(db)
    .await?;
    let found = found.into_iter().map(|(date, messages, voice)| MemberDay {
        date,
        messages,
        voice,
    });
    Ok(found.collect())
}
