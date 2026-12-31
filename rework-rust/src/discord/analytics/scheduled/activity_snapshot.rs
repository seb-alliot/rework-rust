//! Who is there on each server, every ten minutes (`runActivitySnapshot`): the day keeps
//! the last state and the largest, the hour the heat map of the page.
use runique::{chrono::Timelike, prelude::*, sea_orm::Condition};
use sea_query::{Asterisk, Func, OnConflict};

use super::{as_count, servers_here};
use crate::consent;
use base_bot::presence;
use base_database::db::now;
use base_discord::requests::{api::as_bot, checked_id};
use base_discord_people::presence_status::PresenceStatus;
use base_redis::member_directory;
use discord_shared::{checks::failures::Failed, server::counts::adding_up::largest, voices::voice};
use entities_measures::{
    guild_daily_stat as daily, guild_hourly_stat as hourly, member_daily_stat as member_day,
};

/// All the servers are spread over it, and the next run starts a minute later.
const SPREAD_OVER: Duration = Duration::from_secs(540);

/// What Discord counts of a server.
#[derive(Deserialize)]
struct Estimated {
    #[serde(rename = "approximate_member_count")]
    members: i32,
    #[serde(rename = "approximate_presence_count")]
    present: i32,
}

/// `None` for what nobody can tell now.
struct State {
    members: i32,
    online: i32,
    known: Option<Known>,
    in_voice: Option<i32>,
}

/// What only the directory of the members says.
struct Known {
    idle: i32,
    do_not_disturb: i32,
    bots: i32,
}

pub async fn measure_everywhere(engine: &AEngine) -> Result<(), Failed> {
    let started_at = now();
    let guild_ids = servers_here();
    let Some(pause) = SPREAD_OVER.checked_div(u32::try_from(guild_ids.len()).unwrap_or(u32::MAX))
    else {
        return Ok(());
    };
    for (at, guild_id) in guild_ids.into_iter().enumerate() {
        if at > 0 {
            tokio::time::sleep(pause).await;
        }
        if presence::is_blocked() {
            return Ok(());
        }
        if consent::is_given(engine, &guild_id).await
            && let Err(error) = measure(engine, &guild_id, started_at).await
        {
            tracing::error!(%error, guild_id, "état du serveur non enregistré");
        }
    }
    Ok(())
}

async fn measure(engine: &AEngine, guild_id: &str, at: NaiveDateTime) -> Result<(), DbErr> {
    let Some(state) = state_of(engine, guild_id).await else {
        return Ok(());
    };
    let day = at.date().to_string();
    let active = active_members(&engine.db, guild_id, &day).await?;
    write_day(&engine.db, guild_id, &day, &state, active).await?;
    write_hour(&engine.db, guild_id, &day, at.hour(), &state).await
}

/// One question to Discord: its count of the members isn't written anywhere else.
async fn state_of(engine: &AEngine, guild_id: &str) -> Option<State> {
    let estimated = async {
        let id = checked_id(guild_id)?;
        as_bot::<Estimated>(&format!("/guilds/{id}?with_counts=true")).await
    };
    let estimated = estimated
        .await
        .inspect_err(|error| tracing::warn!(%error, guild_id, "effectif du serveur illisible"))
        .ok()?;

    let live = member_directory::live(engine, guild_id).await;
    let with_status = |status: PresenceStatus| {
        let there = live.presences.values();
        as_count(there.filter(|there| **there == status).count())
    };
    // The bot is always among the bots it writes: without any, nothing was written.
    let known = (!live.bots.is_empty()).then(|| Known {
        idle: with_status(PresenceStatus::Idle),
        do_not_disturb: with_status(PresenceStatus::DoNotDisturb),
        bots: as_count(live.bots.len()),
    });
    let online = match as_count(live.presences.len()) {
        0 if estimated.members > 1 => estimated.present,
        online => online,
    };
    let in_voice = voice::is_known(guild_id).then(|| {
        let places = voice::kept(|id| id == guild_id);
        as_count(places.values().map(HashMap::len).sum())
    });
    Some(State {
        members: estimated.members,
        online,
        known,
        in_voice,
    })
}

/// Who wrote or talked on that day, and who talked.
async fn active_members(db: &ADb, guild_id: &str, day: &str) -> Result<(i32, i32), DbErr> {
    use member_day::{Column, Entity};

    let count = |who: Condition| Func::count(Expr::col(Asterisk)).filter(who);
    let talked = Condition::all().add(Column::VoiceMinutes.gt(0));
    let active = Condition::any()
        .add(Column::MessagesCount.gt(0))
        .add(Column::VoiceMinutes.gt(0));
    let counted: Option<(i64, i64)> = Entity::find()
        .select_only()
        .expr_as(count(active), "active")
        .expr_as(count(talked), "talked")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.eq(day))
        .into_tuple()
        .one(db)
        .await?;
    let (active, talked) = counted.unwrap_or_default();
    let as_written = |counted: i64| i32::try_from(counted).unwrap_or(i32::MAX);
    Ok((as_written(active), as_written(talked)))
}

async fn write_day(
    db: &ADb,
    guild_id: &str,
    day: &str,
    state: &State,
    (active, talked): (i32, i32),
) -> Result<(), DbErr> {
    use daily::Column;

    let mut row = daily::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        date_key: Set(day.to_string()),
        total_members: Set(state.members),
        online_members: Set(state.online),
        offline_members: Set((state.members - state.online).max(0)),
        active_members: Set(active),
        active_voice_members: Set(talked),
        peak_online: Set(state.online),
        peak_voice: Set(state.in_voice.unwrap_or(0)),
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut written = OnConflict::columns([Column::GuildId, Column::DateKey]);
    written
        .update_columns([
            Column::TotalMembers,
            Column::OnlineMembers,
            Column::OfflineMembers,
            Column::ActiveMembers,
            Column::ActiveVoiceMembers,
            Column::UpdatedAt,
        ])
        .value(Column::PeakOnline, largest(Column::PeakOnline))
        .value(Column::PeakVoice, largest(Column::PeakVoice));
    // Unknown, they stay as they were last told: zero would be a figure.
    if let Some(known) = &state.known {
        row.idle_members = Set(known.idle);
        row.dnd_members = Set(known.do_not_disturb);
        row.total_bots = Set(known.bots);
        row.total_humans = Set((state.members - known.bots).max(0));
        written.update_columns([
            Column::IdleMembers,
            Column::DndMembers,
            Column::TotalBots,
            Column::TotalHumans,
        ]);
    }
    daily::Entity::insert(row)
        .on_conflict(written)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

async fn write_hour(
    db: &ADb,
    guild_id: &str,
    day: &str,
    hour: u32,
    state: &State,
) -> Result<(), DbErr> {
    use hourly::Column;

    let row = hourly::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        date_key: Set(day.to_string()),
        hour: Set(i32::try_from(hour).unwrap_or(0)),
        online_members: Set(state.online),
        voice_members: Set(state.in_voice.unwrap_or(0)),
        active_members: Set(state.online),
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut written = OnConflict::columns([Column::GuildId, Column::DateKey, Column::Hour]);
    written
        .update_columns([Column::OnlineMembers, Column::UpdatedAt])
        .value(Column::ActiveMembers, largest(Column::ActiveMembers));
    if state.in_voice.is_some() {
        written.update_column(Column::VoiceMembers);
    }
    hourly::Entity::insert(row)
        .on_conflict(written)
        .exec_without_returning(db)
        .await?;
    Ok(())
}
