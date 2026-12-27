//! `GET /analytics/members/overview`: how many members the server has day by
//! day, where the newcomers come from, who invited them, and how they settle.
mod answers;
mod arrivals;
mod rows;
mod sources;

pub use answers::{
    ListedAccountAge, ListedArrivalSource, MembersOfDay, ShownArrivals, ShownArrivalsAccountAge,
    ShownArrivalsLeft24h, ShownMembersOverview, ShownMembersOverviewSources, ShownOnboarding,
    ShownServerTag,
};
use runique::prelude::*;

use crate::{
    Asked, discord_server, enter_to_read, kept_if, kept_or_read,
    reading::periods::{Range, each_day, key, text_asked},
    share,
};
use arrivals::{Day, Newcomers};
use base_discord::server_content::server::Server;
use base_web::response::Failure;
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

/// How old an account is when it comes: under so many days, then the others.
const AGES: [&str; 5] = ["under1d", "under7d", "under30d", "under365d", "over365d"];
const AGE_LIMITS: [i64; 4] = [1, 7, 30, 365];

/// Where a newcomer comes from.
const SOURCES: [&str; 4] = ["invite", "vanity", "label", "unknown"];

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
) -> (Vec<MembersOfDay>, Vec<i32>) {
    let (mut members, mut members_before, mut tag_holders) = (0, 0, None);
    let mut holders: Vec<i32> = Vec::new();
    let days_before = each_day(range.previous_start, range.previous_end);
    let series: Vec<_> = each_day(range.start, range.end)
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
            MembersOfDay {
                date_key,
                members,
                joined: of(day, |day| day.members_joined),
                left: of(day, |day| day.members_left),
                peak_online: of(day, |day| day.peak_online),
                online_members: of(day, |day| day.online_members),
                tag_holders,
                prev_members: members_before,
                prev_joined: of(day_before, |day| day.members_joined),
                prev_left: of(day_before, |day| day.members_left),
                prev_peak_online: of(day_before, |day| day.peak_online),
                prev_online_members: of(day_before, |day| day.online_members),
            }
        })
        .collect();
    (series, holders)
}

/// How old the accounts were, and how the newcomers settled.
fn newcomers_shown<'a>(newcomers: &Newcomers, server: Option<&'a Server>) -> ShownArrivals<'a> {
    let Newcomers {
        came,
        younger: [a_day, a_week, a_month, a_year],
        aged,
        welcomed,
        left_at_once,
    } = *newcomers;
    let ages = [
        a_day,
        a_week - a_day,
        a_month - a_week,
        a_year - a_month,
        aged - a_year,
    ];
    let ages: Vec<_> = AGES
        .iter()
        .zip(ages)
        .map(|(name, count)| ListedAccountAge { key: name, count })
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
            known: aged,
            buckets: ages,
        },
        onboarding: welcome,
        left24h: ShownArrivalsLeft24h {
            count: left_at_once,
            rate: share(left_at_once, came),
        },
    }
}
