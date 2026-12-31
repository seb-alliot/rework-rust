//! `/serverstats`: what happened on the server over a period, in one picture.
use runique::{
    prelude::*,
    sea_orm::sea_query::{Expr, ExprTrait},
};

use super::{days_asked, first_day, not_drawn, refuse_outside_servers, server_tops, shown_picture};
use base_bot::told::analytics::{ServerFigures, ServerStats, server_stats_picture};
use base_discord::{
    Refusal,
    server_content::server::{self, Server},
};
use base_discord_people::identities::still_icon_of;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};
use entities_measures::{guild_daily_stat as day, member_daily_stat as member};

const ICON_SIZE: u16 = 128;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse_outside_servers(call, "x1_serverstats_guild_only").await;
    };
    call.answer_later().await?;

    let db = &call.engine.db;
    let days = days_asked(call);
    let since = first_day(days);
    let known = server::server(guild_id).await.map_err(Refusal::from)?;
    let server = (*known).as_ref();
    let channel_id = call.channel_ids.first().map(String::as_str);
    let (daily, active_members, tops) = tokio::try_join!(
        daily(db, guild_id, &since),
        active_members(db, guild_id, &since),
        server_tops::read(db, guild_id, server, &since, channel_id, call.lang),
    )?;

    let total =
        |figure: fn(&Daily) -> i32| -> i64 { daily.iter().map(|day| i64::from(figure(day))).sum() };
    let unknown = said(call.lang, "x1_serverstats_unknown_guild");
    let asked = ServerStats {
        guild_id,
        guild_name: server.map_or(&unknown, |server| &server.name),
        icon_url: server.and_then(|server| still_icon_of(server, ICON_SIZE, "png")),
        period_days: days,
        stats: ServerFigures {
            total_messages: total(|(messages, _, _)| *messages),
            total_voice: total(|(_, minutes, _)| *minutes),
            new_members: total(|(_, _, joined)| *joined),
            active_members,
            total_members: member_count(server),
        },
        daily_messages: daily.iter().map(|(messages, _, _)| *messages).collect(),
        tops,
        locale: call.lang.code(),
    };
    let drawn = server_stats_picture(&asked).await;
    let picture = drawn.map_err(|error| not_drawn(&error))?;
    let footer = said_with(
        call.lang,
        "x1_serverstats_footer",
        &[("user", &call.user.name)],
    );
    call.edit_answer(&shown_picture("serverstats.png", picture, footer))
        .await
}

fn member_count(server: Option<&Server>) -> i64 {
    server.and_then(|server| server.member_count).unwrap_or(0)
}

/// The messages, the minutes in voice and the arrivals of a day.
type Daily = (i32, i32, i32);

async fn daily(db: &ADb, guild_id: &str, since: &str) -> Result<Vec<Daily>, Failed> {
    let days = search!(day::Entity => GuildId eq guild_id, DateKey gte since, asc DateKey)
        .into_select()
        .select_only()
        .columns([
            day::Column::MessagesCount,
            day::Column::VoiceMinutes,
            day::Column::MembersJoined,
        ])
        .into_tuple::<Daily>()
        .all(db)
        .await?;
    Ok(days)
}

async fn active_members(db: &ADb, guild_id: &str, since: &str) -> Result<i64, Failed> {
    let count = search!(member::Entity => GuildId eq guild_id, DateKey gte since)
        .into_select()
        .select_only()
        .column_as(
            Expr::col(member::Column::UserId).count_distinct(),
            "members",
        )
        .into_tuple::<i64>()
        .one(db)
        .await?;
    Ok(count.unwrap_or(0))
}
