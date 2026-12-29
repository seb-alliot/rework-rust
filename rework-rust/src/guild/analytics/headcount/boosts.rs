//! `GET /analytics/boosts?days=`: the boosts of the server, who gives them now,
//! who stopped, and how they moved day by day.
use runique::chrono::{TimeDelta, Utc};
use runique::prelude::*;

use crate::{
    Asked, discord_server, enter_to_read, kept_if, kept_or_read,
    reading::periods::{days_asked, each_day, key, moved},
    rounded,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_progression::{boost_event as event, guild_boost_snapshot as snapshot};
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};

const KEPT_SECONDS: u64 = 120;
const EVENTS_SHOWN: u64 = 300;
const STOPS_READ: u64 = 50;
const DAY_SECONDS: f64 = 86_400.0;
/// The boosts each level takes, from the highest.
const LEVELS: [(i64, u8); 3] = [(14, 3), (7, 2), (2, 1)];

const STOPPED: &str = "STOP";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBoosts {
    pub boost_count: i64,
    pub tier: u8,
    pub booster_count: usize,
    pub started: usize,
    pub stopped: usize,
    pub avg_current_days: Option<i64>,
    pub avg_ended_days: Option<i64>,
    pub series: Vec<DayOfBoosts>,
    pub boosters: Vec<Booster>,
    pub former_boosters: Vec<FormerBooster>,
    pub events: Vec<ShownEvent>,
}

/// `null` for a day nothing was noted.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayOfBoosts {
    pub date: String,
    pub boost_count: Option<i32>,
    pub booster_count: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Booster {
    pub user_id: String,
    pub since: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormerBooster {
    pub user_id: String,
    pub since: Option<String>,
    pub ended_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvent {
    pub user_id: String,
    /// `START` or `STOP`.
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub at: String,
    pub since: Option<String>,
}

/// `GET /analytics/boosts?days=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let days = days_asked(&asked, "days", 30, 1, 365);
    let cache_key = format!("guild:{guild_id}:analytics:boosts:{days}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let now = Utc::now().naive_utc();
        let from = now - TimeDelta::days(days);
        // The bot writes each boost on the profile as it starts and stops.
        let boosting = search!(profile::Entity =>
            GuildId eq data_server(db, guild_id).await, BoostingSince not_null,
            GuildLeftAt isnull, IsBot eq false, asc BoostingSince)
        .into_select()
        .select_only()
        .columns([profile::Column::UserId, profile::Column::BoostingSince])
        .into_tuple::<(String, NaiveDateTime)>()
        .all(db);
        let (boosting, snapshots, events, stops) = tokio::try_join!(
            boosting,
            search!(snapshot::Entity =>
                GuildId eq guild_id, DateKey gte key(from.date()), asc DateKey)
            .all(db),
            search!(event::Entity => GuildId eq guild_id, CreatedAt gte from, desc CreatedAt)
                .limit(EVENTS_SHOWN)
                .all(db),
            search!(event::Entity => GuildId eq guild_id, Kind eq STOPPED, desc CreatedAt)
                .limit(STOPS_READ)
                .all(db),
        )?;
        let (server, answered) = discord_server(guild_id).await;
        let server = (*server).as_ref();
        let last_noted = snapshots.last().map(|noted| i64::from(noted.boost_count));
        let boost_count = server
            .and_then(|server| server.boost_count)
            .or(last_noted)
            .unwrap_or(0);

        let days_since = |start: NaiveDateTime, end: NaiveDateTime| {
            (end - start).num_seconds() as f64 / DAY_SECONDS
        };
        let current = boosting.iter().map(|(_, since)| days_since(*since, now));
        let is_stop = |event: &&event::Model| event.kind == STOPPED;
        let ended = events
            .iter()
            .filter(is_stop)
            .filter_map(|event| Some(days_since(event.boosting_since?, event.created_at)));
        let stopped = events.iter().filter(is_stop).count();

        let noted: HashMap<&str, &snapshot::Model> = snapshots
            .iter()
            .map(|noted| (noted.date_key.as_str(), noted))
            .collect();
        let series = each_day(moved(now.date(), 1 - days), now.date())
            .into_iter()
            .map(|day| {
                let date = key(day);
                let noted = noted.get(date.as_str());
                DayOfBoosts {
                    boost_count: noted.map(|noted| noted.boost_count),
                    booster_count: noted.map(|noted| noted.booster_count),
                    date,
                }
            })
            .collect();

        let mut met: HashSet<&str> = boosting.iter().map(|(id, _)| id.as_str()).collect();
        let former_boosters = stops
            .iter()
            .filter(|stop| met.insert(&stop.user_id))
            .map(|stop| FormerBooster {
                user_id: stop.user_id.clone(),
                since: stop.boosting_since.as_ref().map(iso_date),
                ended_at: iso_date(&stop.created_at),
            })
            .collect();
        let shown = ShownBoosts {
            boost_count,
            tier: server.map_or_else(|| level_of(boost_count), |server| server.premium_tier),
            booster_count: boosting.len(),
            started: events.len() - stopped,
            stopped,
            avg_current_days: average(current.collect()),
            avg_ended_days: average(ended.collect()),
            series,
            boosters: boosting
                .iter()
                .map(|(user_id, since)| Booster {
                    user_id: user_id.clone(),
                    since: iso_date(since),
                })
                .collect(),
            former_boosters,
            events: events
                .iter()
                .map(|event| ShownEvent {
                    user_id: event.user_id.clone(),
                    kind: if event.kind == STOPPED {
                        STOPPED
                    } else {
                        "START"
                    },
                    at: iso_date(&event.created_at),
                    since: event.boosting_since.as_ref().map(iso_date),
                })
                .collect(),
        };
        kept_if(&shown, answered)
    })
    .await
}

fn average(days: Vec<f64>) -> Option<i64> {
    let count = days.len();
    (count > 0).then(|| rounded(days.iter().sum::<f64>() / count as f64) as i64)
}

fn level_of(boosts: i64) -> u8 {
    LEVELS
        .iter()
        .find(|(needed, _)| boosts >= *needed)
        .map_or(0, |(_, level)| *level)
}
