//! `GET /analytics/members/overview`: how many members the server has day by
//! day, where the newcomers come from, who invited them, and how they settle.
mod arrivals;
mod rows;
mod sources;

use crate::headcount::members_overview::sources::ListedLink;
use crate::headcount::members_overview::sources::ShownInviter;
use runique::prelude::Serialize;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{
    Asked, discord_server, enter_to_read, kept_if, kept_or_read,
    reading::periods::{Range, each_day, key, text_asked},
    share,
};
use arrivals::{Day, Newcomer, left_within_a_day};
use base::{common::web::response::Failure, discord::server_content::server::Server};
use guild_core::{access::InGuild, network::data_server};
use rows::{Rows, read_rows};
use sources::{Sources, shown_inviters, shown_links};

const KEPT_SECONDS: u64 = 300;

const MOST_ARRIVALS: u64 = 50_000;

const SHOWN_LINKS: usize = 15;

const SHOWN_INVITERS: usize = 25;

const DAY_MILLISECONDS: i64 = 24 * 3600 * 1000;

/// Discord's screen a newcomer goes through before they can write.
const SCREENING: &str = "MEMBER_VERIFICATION_GATE_ENABLED";

/// How old an account is when it comes, under so many days.
const AGES: [(&str, f64); 5] = [
    ("under1d", 1.0),
    ("under7d", 7.0),
    ("under30d", 30.0),
    ("under365d", 365.0),
    ("over365d", f64::INFINITY),
];

/// Where a newcomer comes from.
const SOURCES: [&str; 4] = ["invite", "vanity", "label", "unknown"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMembersOverview<'a> {
    pub range: Value,
    pub member_count: Option<i64>,
    pub series: Vec<Value>,
    pub tag: Option<ShownServerTag>,
    pub sources: ShownMembersOverviewSources<'a>,
    pub inviters: Vec<ShownInviter>,
    pub newcomers: ShownArrivals<'a>,
}

#[derive(Serialize)]
pub struct ShownMembersOverviewSources<'a> {
    pub tracked: i64,
    pub kinds: Vec<ListedArrivalSource<'a>>,
    pub links: Vec<ListedLink<'a>>,
}

#[derive(Serialize)]
pub struct ListedArrivalSource<'a> {
    pub kind: &'a str,
    pub joined: i64,
    pub retention: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownServerTag {
    pub holders: i32,
    pub gained: i32,
    pub unknown_joins: i64,
    pub unknown_share: Option<f64>,
    pub days_measured: usize,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let with_bots = text_asked(&asked, "includeBots") == Some("1");
    let (start, end) = range.keys();
    let cache_key = format!(
        "guild:{guild_id}:analytics:members-overview:{start}:{end}:{}",
        if with_bots { "b" } else { "" }
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        let ((server, answered), rows) = tokio::join!(
            discord_server(guild_id),
            read_rows(db, guild_id, &data_id, &range)
        );
        let server = (*server).as_ref();
        let Rows {
            now,
            before,
            arrivals,
            brought_before,
            labels,
            newcomers,
            bots,
        } = rows?;

        let (series, holders) = series(&range, &now, &before, with_bots);

        let labels: HashMap<&str, &str> = labels
            .iter()
            .map(|(code, label)| (code.as_str(), label.as_str()))
            .collect();
        let vanity = server.and_then(|server| server.vanity_url_code.as_deref());
        let vanity = vanity.filter(|code| !code.is_empty());
        let sources = Sources::of(&arrivals, &labels, vanity);
        let arrived = arrivals.len() as i64;
        let links = shown_links(sources.links, &labels, vanity);
        let inviters = shown_inviters(db, guild_id, sources.inviters, brought_before).await?;
        let sources = sources.kinds;

        let member_count = server.and_then(|server| server.member_count).map(|count| {
            let bots = if with_bots { 0 } else { bots.unwrap_or(0) };
            (count - i64::from(bots)).max(0)
        });
        // Discord doesn't tell which arrivals a tag brings: those without a
        // source are shown beside the holders.
        let unknown = sources[3].joined;
        let tag = holders
            .first()
            .zip(holders.last())
            .map(|(first, last)| ShownServerTag {
                holders: *last,
                gained: last - first,
                unknown_joins: unknown,
                unknown_share: share(unknown, arrived),
                days_measured: holders.len(),
            });
        let sources: Vec<_> = SOURCES
            .iter()
            .zip(&sources)
            .map(|(name, came)| ListedArrivalSource {
                kind: name,
                joined: came.joined,
                retention: came.retention(),
            })
            .collect();
        let read = ShownMembersOverview {
            range: range.shown(),
            member_count,
            series,
            tag,
            sources: ShownMembersOverviewSources {
                tracked: arrived,
                kinds: sources,
                links,
            },
            inviters,
            newcomers: newcomers_shown(&newcomers, server),
        };
        kept_if(&read, answered)
    })
    .await
}

/// The members day by day, over the period and the one before, then who wore
/// the tag of the server on the days it was measured. A day without a line
/// keeps the members of the day before.
fn series(
    range: &Range,
    now: &HashMap<String, Day>,
    before: &HashMap<String, Day>,
    with_bots: bool,
) -> (Vec<Value>, Vec<i32>) {
    let (mut members, mut members_before, mut tag_holders) = (0, 0, None);
    let mut holders: Vec<i32> = Vec::new();
    let days_before = each_day(range.previous_start, range.previous_end);
    let series: Vec<Value> = each_day(range.start, range.end)
        .into_iter()
        .zip(days_before)
        .map(|(day, day_before)| {
            let date_key = key(day);
            let day = now.get(&date_key);
            let day_before = before.get(&key(day_before));
            let known = |day: &Day| Some(day.members(with_bots)).filter(|members| *members > 0);
            members = day.and_then(known).unwrap_or(members);
            members_before = day_before.and_then(known).unwrap_or(members_before);
            tag_holders = day.and_then(|day| day.tag_holders).or(tag_holders);
            holders.extend(tag_holders);
            let of = |day: Option<&Day>, value: fn(&Day) -> i32| day.map_or(0, value);
            json!({
                "dateKey": date_key,
                "members": members,
                "joined": of(day, |day| day.members_joined),
                "left": of(day, |day| day.members_left),
                "peakOnline": of(day, |day| day.peak_online),
                "onlineMembers": of(day, |day| day.online_members),
                "tagHolders": tag_holders,
                "prevMembers": members_before,
                "prevJoined": of(day_before, |day| day.members_joined),
                "prevLeft": of(day_before, |day| day.members_left),
                "prevPeakOnline": of(day_before, |day| day.peak_online),
                "prevOnlineMembers": of(day_before, |day| day.online_members),
            })
        })
        .collect();
    (series, holders)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownArrivals<'a> {
    pub joined: i64,
    pub account_age: ShownArrivalsAccountAge<'a>,
    pub onboarding: Option<ShownOnboarding>,
    pub left24h: ShownArrivalsLeft24h,
}

#[derive(Serialize)]
pub struct ShownArrivalsLeft24h {
    pub count: i64,
    pub rate: Option<f64>,
}

#[derive(Serialize)]
pub struct ShownArrivalsAccountAge<'a> {
    pub known: i64,
    pub buckets: Vec<ListedAccountAge<'a>>,
}

#[derive(Serialize)]
pub struct ShownOnboarding {
    pub completed: i64,
    pub rate: Option<f64>,
}

#[derive(Serialize)]
pub struct ListedAccountAge<'a> {
    pub key: &'a str,
    pub count: i64,
}

/// How old the accounts were, and how the newcomers settled.
fn newcomers_shown<'a>(newcomers: &'a [Newcomer], server: Option<&'a Server>) -> ShownArrivals<'a> {
    let mut ages = [0_i64; AGES.len()];
    let (mut welcomed, mut left_at_once) = (0_i64, 0_i64);
    for (created_at, joined_at, left_at, welcomed_at) in newcomers {
        if let (Some(created_at), Some(joined_at)) = (created_at, joined_at) {
            let age = (*joined_at - *created_at).num_milliseconds();
            let age = age as f64 / DAY_MILLISECONDS as f64;
            let bracket = AGES.iter().position(|(_, under)| age < *under);
            ages[bracket.unwrap_or(AGES.len() - 1)] += 1;
        }
        welcomed += i64::from(welcomed_at.is_some());
        if let (Some(joined_at), Some(left_at)) = (joined_at, left_at) {
            left_at_once += i64::from(left_within_a_day(*joined_at, *left_at));
        }
    }
    let came = newcomers.len() as i64;
    let ages_known: i64 = ages.iter().sum();
    let ages: Vec<_> = AGES
        .iter()
        .zip(ages)
        .map(|((name, _), count)| ListedAccountAge { key: name, count })
        .collect();
    // Without that screen nobody has a date: a 0 % would look like a
    // problem.
    let has_screening = server.is_some_and(|server| {
        let features = &server.protection.features;
        features.iter().any(|feature| feature == SCREENING)
    });
    let welcome = (has_screening || welcomed > 0).then(|| ShownOnboarding {
        completed: welcomed,
        rate: share(welcomed, came),
    });
    ShownArrivals {
        joined: came,
        account_age: ShownArrivalsAccountAge {
            known: ages_known,
            buckets: ages,
        },
        onboarding: welcome,
        left24h: ShownArrivalsLeft24h {
            count: left_at_once,
            rate: share(left_at_once, came),
        },
    }
}
