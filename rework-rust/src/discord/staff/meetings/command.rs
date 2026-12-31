//! `/meeting`: the staff plans its meetings, reads them and says who is there
//! (`apps/bot/src/commands/admin/meeting.ts`).
use runique::{chrono::TimeDelta, prelude::*};

use base_database::db::{now, read_column};
use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use base_scheduling::time_zones::zone_of;
use base_web::response::Failure;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{PRIMARY, done, notice, refusal},
    sending::calls::CommandCall,
    server::servers::team_server,
    written_time::{self, Delay},
};
use entities_servers::guild;
use entities_team::{staff_meeting as meeting, staff_meeting_presence::PresenceStatus};
use guild_core::network::data_server;
use guild_staff::agenda::planned_meetings::{
    NewMeeting,
    answers::{excuse_again, give},
    plan,
};
use guild_staff_file::{Team, line_of};

use crate::nearby::nearest;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    // That of the community, even typed on its staff's own server.
    let guild_id = team_server(&call.engine, guild_id).await?;
    let team = Team::of(&call.engine, &guild_id).await;
    let Some(line) = line_of(&team, &call.user_id).await? else {
        return refuse(call, "denied_title", "denied_body").await;
    };
    match call.path().as_slice() {
        ["checkin"] => check_in(call, &guild_id, &line.id).await,
        ["list"] => list(call, &guild_id).await,
        ["sync"] => excuse_who_is_away(call, &guild_id).await,
        ["create"] => create(call, &guild_id).await,
        _ => Ok(()),
    }
}

/// `name`: the end of the name of the text.
fn word(call: &CommandCall, name: &str) -> String {
    said(call.lang, &format!("x1_meeting_{name}"))
}

async fn refuse(call: &CommandCall, title: &str, why: &str) -> Result<(), Failed> {
    let why = word(call, why);
    refuse_saying(call, title, &why).await
}

async fn refuse_saying(call: &CommandCall, title: &str, why: &str) -> Result<(), Failed> {
    let refusal = refusal(&Emojis::of_discord().await, &word(call, title), why);
    call.edit_answer(&refusal).await
}

async fn succeed(
    call: &CommandCall,
    title: &str,
    text: &str,
    values: &[(&str, &str)],
) -> Result<(), Failed> {
    let text = said_with(call.lang, &format!("x1_meeting_{text}"), values);
    let answer = done(&Emojis::of_discord().await, &word(call, title), &text);
    call.edit_answer(&answer).await
}

async fn check_in(call: &CommandCall, guild_id: &str, line: &str) -> Result<(), Failed> {
    const AROUND: TimeDelta = TimeDelta::hours(6);

    let db = &call.engine.db;
    let Some(held) = nearest(db, guild_id, AROUND, AROUND).await? else {
        return refuse(call, "none_title", "none_active").await;
    };
    give(db, guild_id, &held, line, PresenceStatus::Present, "").await?;
    let title = [("title", held.title.as_str())];
    succeed(call, "checkin_title", "checkin_body", &title).await
}

async fn list(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    const SHOWN: u64 = 5;
    /// One that just started is still of use.
    const STARTED_SINCE: TimeDelta = TimeDelta::hours(2);

    let db = &call.engine.db;
    let data_id = data_server(db, guild_id).await;
    let next = search!(meeting::Entity =>
        GuildId eq data_id, ScheduledAt gt now() - STARTED_SINCE, asc ScheduledAt)
    .limit(SHOWN)
    .all(db)
    .await?;
    let emojis = Emojis::of_discord().await;
    if next.is_empty() {
        let (title, text) = (word(call, "none_title"), word(call, "none_upcoming"));
        return call.edit_answer(&notice(&emojis, &title, &text)).await;
    }

    let title = format!("### :calendar: {}", word(call, "list_title"));
    let lines = next.iter().map(|planned| {
        let at = planned.scheduled_at.and_utc().timestamp();
        let status = [("status", planned.status.db_value())];
        let status = said_with(call.lang, "x1_meeting_list_status", &status);
        let title = &planned.title;
        (
            format!("**{title}**: <t:{at}:F> (<t:{at}:R>)"),
            format!("-# {status}"),
        )
    });
    let mut parts = vec![
        Component::text(emojis.draw(&title)),
        Component::separator(true),
    ];
    // The title of a meeting isn't read as one of our signs.
    let dot = emojis.draw(":dot:");
    parts.extend(lines.map(|(when, status)| Component::text(format!("{dot} {when}\n{status}"))));
    let card = Component::container(Some(PRIMARY), parts);
    call.edit_answer(&Message::components(vec![card])).await
}

async fn excuse_who_is_away(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    const AROUND: TimeDelta = TimeDelta::hours(24);

    let db = &call.engine.db;
    let Some(next) = nearest(db, guild_id, AROUND, AROUND).await? else {
        return refuse(call, "none_title", "none_sync").await;
    };
    excuse_again(db, guild_id, &next).await?;
    let title = [("title", next.title.as_str())];
    succeed(call, "sync_title", "sync_body", &title).await
}

async fn create(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let (Some(title), Some(date)) = (call.text("title"), call.text("date")) else {
        return Ok(());
    };
    let of_server = (guild::Column::Id, guild_id);
    let zone =
        read_column::<guild::Entity, String>(&call.engine.db, guild::Column::Timezone, of_server)
            .await?;
    let zone = zone_of(zone.as_deref());
    let Some(starts_at) = written_time::read(date, zone, now(), Delay::Ahead) else {
        return refuse(call, "bad_date_title", "bad_date_body").await;
    };
    let new = NewMeeting {
        author_id: &call.user_id,
        title,
        description: call.text("description").unwrap_or_default(),
        starts_at,
        ends_at: None,
        timezone: None,
    };
    match plan(&call.engine, guild_id, new).await {
        Ok(_) => {
            let at = starts_at.and_utc().timestamp().to_string();
            let values = [("title", title), ("ts", at.as_str())];
            succeed(call, "created_title", "created_body", &values).await
        }
        Err(refusal @ Failure::Refused(..)) => {
            let why = refusal.said().unwrap_or_default();
            refuse_saying(call, "create_fail_title", &why).await
        }
        Err(failure) => {
            tracing::error!(?failure, guild_id, "réunion non créée");
            refuse(call, "error_title", "create_error").await
        }
    }
}
