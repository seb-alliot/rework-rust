//! `GET /analytics/activity`: the messages, the voice, the active members and
//! the arrivals day by day, against the period before, with the busiest
//! channels and the days out of the ordinary.
mod reads;
mod unusual_days;

use runique::prelude::*;

use crate::{
    Asked, discord_server, enter_to_read, kept_if, kept_or_read,
    reading::{
        periods::{Range, ShownRange, each_day, key, moved, text_asked, today},
        scope::Scope,
    },
    remembered_channels::channel_names,
};
use base_discord::server_content::server::Server;
use base_web::response::Failure;
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};
use reads::{Reading, folded};
use unusual_days::{REFERENCE_DAYS, UnusualDay, found_in, with_drivers};

const KEPT_SECONDS: u64 = 120;
const CHANNELS_SHOWN: usize = 5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownActivity<'a> {
    pub range: ShownRange,
    /// The voice isn't kept by channel and by member at once.
    pub voice_available: bool,
    /// The arrivals and the departures never follow the filters.
    pub joins_filtered: bool,
    pub kpis: Figures,
    pub series: Vec<ShownDay>,
    pub top_channels: Vec<BusyChannel<'a>>,
    pub anomalies: Vec<UnusualDay>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Figures {
    pub messages: Compared,
    pub active_members: Compared,
    pub voice_minutes: Compared,
    pub net_joins: Compared,
    pub joined: i64,
    pub left: i64,
    /// `null` when Discord doesn't answer.
    pub member_count: Option<i64>,
}

#[derive(Serialize)]
pub struct Compared {
    pub value: i64,
    pub previous: i64,
}

/// A day, and the one as far into the period before.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDay {
    pub date_key: String,
    pub messages: i64,
    pub voice_minutes: i64,
    pub prev_messages: i64,
    pub prev_voice_minutes: i64,
    pub active_members: i64,
    pub prev_active_members: i64,
    pub joined: i64,
    pub left: i64,
    pub prev_joined: i64,
    pub prev_left: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BusyChannel<'a> {
    pub channel_id: &'a str,
    pub name: Option<&'a str>,
    pub messages: i64,
}

/// `GET /analytics/activity?includeBots=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    enter_to_read(&engine.db, &member, &mut asked).await?;
    read_for(&engine, &member.guild_id, &asked).await
}

/// The same, once who asks may read it: a report has no member behind it.
pub(crate) async fn read_for(
    engine: &AEngine,
    guild_id: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let range = Range::asked(asked);
    let scope = Scope::asked(db, guild_id, asked).await?;
    let with_bots = text_asked(asked, "includeBots") == Some("1");
    let cache_key = format!(
        "guild:{guild_id}:analytics:activity:{}:{}",
        scope.cache_key(&range),
        if with_bots { "b" } else { "" }
    );
    kept_or_read(engine, &cache_key, KEPT_SECONDS, async {
        let of = Reading {
            db,
            guild_id,
            scope: &scope,
        };
        // The usual of a day is that of the same days of the week before it.
        let first = range
            .previous_start
            .min(moved(range.start, -REFERENCE_DAYS));
        let (days, active, flow, channels) = tokio::try_join!(
            of.each_day(first, range.end),
            of.active_each_day(range.previous_start, range.end),
            of.flow(range.previous_start, range.end),
            of.busy_channels(&range),
        )?;
        let (active_now, active_before) = tokio::try_join!(
            of.active(range.start, range.end),
            of.active(range.previous_start, range.previous_end),
        )?;

        let previous_days = each_day(range.previous_start, range.previous_end);
        let series: Vec<ShownDay> = each_day(range.start, range.end)
            .into_iter()
            .zip(previous_days)
            .map(|(day, before)| {
                let (day, before) = (key(day), key(before));
                let (now, earlier) = (days.of(&day), days.of(&before));
                let (came, came_before) = (flow.of(&day), flow.of(&before));
                ShownDay {
                    messages: now.messages,
                    voice_minutes: now.voice_minutes,
                    prev_messages: earlier.messages,
                    prev_voice_minutes: earlier.voice_minutes,
                    active_members: active.get(&day).copied().unwrap_or(0),
                    prev_active_members: active.get(&before).copied().unwrap_or(0),
                    joined: came.joined,
                    left: came.left,
                    prev_joined: came_before.joined,
                    prev_left: came_before.left,
                    date_key: day,
                }
            })
            .collect();

        // The day under way would pass for a quiet one.
        let today = today();
        let over: Vec<NaiveDate> = each_day(range.start, range.end)
            .into_iter()
            .filter(|day| *day < today)
            .collect();
        let (server, answered) = discord_server(guild_id).await;
        let server = (*server).as_ref();
        let anomalies = with_drivers(&of, server, found_in(&over, &days)).await?;

        let mut channels = folded(server, &channels);
        channels.truncate(CHANNELS_SHOWN);
        let ids = channels.iter().map(|(id, _)| *id);
        let names = channel_names(db, guild_id, server, ids).await?;

        let sum = |read: fn(&ShownDay) -> i64| series.iter().map(read).sum::<i64>();
        let (joined, left) = (sum(|day| day.joined), sum(|day| day.left));
        let shown = ShownActivity {
            range: range.shown(),
            voice_available: days.has_voice,
            joins_filtered: false,
            kpis: Figures {
                messages: Compared {
                    value: sum(|day| day.messages),
                    previous: sum(|day| day.prev_messages),
                },
                active_members: Compared {
                    value: active_now,
                    previous: active_before,
                },
                voice_minutes: Compared {
                    value: sum(|day| day.voice_minutes),
                    previous: sum(|day| day.prev_voice_minutes),
                },
                net_joins: Compared {
                    value: joined - left,
                    previous: sum(|day| day.prev_joined) - sum(|day| day.prev_left),
                },
                joined,
                left,
                member_count: headcount(db, guild_id, server, with_bots).await?,
            },
            top_channels: channels
                .iter()
                .map(|(channel_id, messages)| BusyChannel {
                    channel_id,
                    name: names.get(*channel_id).map(String::as_str),
                    messages: *messages,
                })
                .collect(),
            series,
            anomalies,
        };
        kept_if(&shown, answered && scope.is_certain)
    })
    .await
}

/// How many members the server has, without the bots unless asked.
async fn headcount(
    db: &ADb,
    guild_id: &str,
    server: Option<&Server>,
    with_bots: bool,
) -> Result<Option<i64>, DbErr> {
    let Some(everyone) = server.and_then(|server| server.member_count) else {
        return Ok(None);
    };
    if with_bots {
        return Ok(Some(everyone));
    }
    let bots = search!(profile::Entity =>
        GuildId eq data_server(db, guild_id).await, IsBot eq true, GuildLeftAt isnull)
    .count(db)
    .await?;
    let bots = i64::try_from(bots).unwrap_or(i64::MAX);
    Ok(Some(everyone.saturating_sub(bots).max(0)))
}
