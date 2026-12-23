//! `GET /analytics/members/overview`: how many members the server has day by
//! day, where the newcomers come from, who invited them, and how they settle.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::{
    AVATAR_SIZE, Asked, discord_server, enter_to_read, kept_or_read,
    periods::{Range, each_day, key, text_asked},
    share,
};
use crate::{
    common::response::Failure,
    discord::present_members::{known_members, usual_picture},
    entities::{
        guild_daily_stat as day, guild_invite as link, member_invite as arrival,
        member_profile as profile,
    },
    guild::{access::InGuild, network::data_server},
};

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

#[derive(DerivePartialModel)]
#[sea_orm(entity = "day::Entity")]
struct Day {
    date_key: String,
    total_members: i32,
    total_humans: i32,
    members_joined: i32,
    members_left: i32,
    peak_online: i32,
    online_members: i32,
    tag_holders: Option<i32>,
}

impl Day {
    fn members(&self, with_bots: bool) -> i32 {
        if with_bots || self.total_humans == 0 {
            self.total_members
        } else {
            self.total_humans
        }
    }
}

async fn days(
    db: &ADb,
    guild_id: &str,
    (start, end): (String, String),
) -> Result<HashMap<String, Day>, DbErr> {
    let days = day::Entity::find()
        .filter(day::Column::GuildId.eq(guild_id))
        .filter(day::Column::DateKey.gte(start))
        .filter(day::Column::DateKey.lte(end))
        .into_partial_model::<Day>()
        .all(db)
        .await?;
    Ok(days
        .into_iter()
        .map(|day| (day.date_key.clone(), day))
        .collect())
}

/// Those who came, and among them those still there.
#[derive(Default)]
struct Came {
    joined: i64,
    stayed: i64,
}

impl Came {
    fn add(&mut self, stays: bool) {
        self.joined += 1;
        self.stayed += i64::from(stays);
    }

    fn retention(&self) -> Option<f64> {
        share(self.stayed, self.joined)
    }
}

/// The code, the inviter, their tag, then when the member came and left.
type Arrival = (
    Option<String>,
    Option<String>,
    Option<String>,
    NaiveDateTime,
    Option<NaiveDateTime>,
);
/// When the account was made, came, left, and went through the welcome.
type Newcomer = (
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
);

/// What the arrivals of a link are counted under.
struct ByLink<'a> {
    inviter: Option<&'a str>,
    inviter_tag: Option<&'a str>,
    came: Came,
}

#[derive(Default)]
struct ByInviter<'a> {
    tag: Option<&'a str>,
    came: Came,
    left_at_once: i64,
}

fn left_within_a_day(joined_at: NaiveDateTime, left_at: NaiveDateTime) -> bool {
    (left_at - joined_at).num_milliseconds() < DAY_MILLISECONDS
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
        let (from, over) = range.instants();
        let (from_before, over_before) = range.previous_instants();
        let arrivals = arrival::Entity::find()
            .select_only()
            .columns([
                arrival::Column::InviteCode,
                arrival::Column::InviterId,
                arrival::Column::InviterTag,
                arrival::Column::JoinedAt,
                arrival::Column::LeftAt,
            ])
            .filter(arrival::Column::GuildId.eq(guild_id))
            .filter(arrival::Column::JoinedAt.gte(from))
            .filter(arrival::Column::JoinedAt.lt(over))
            .limit(MOST_ARRIVALS)
            .into_tuple::<Arrival>()
            .all(db);
        let brought_before = arrival::Entity::find()
            .select_only()
            .column(arrival::Column::InviterId)
            .column_as(arrival::Column::Id.count(), "joined")
            .filter(arrival::Column::GuildId.eq(guild_id))
            .filter(arrival::Column::JoinedAt.gte(from_before))
            .filter(arrival::Column::JoinedAt.lt(over_before))
            .filter(arrival::Column::InviterId.is_not_null())
            .group_by(arrival::Column::InviterId)
            .into_tuple::<(String, i64)>()
            .all(db);
        // A link without a label needs no line.
        let labels = link::Entity::find()
            .select_only()
            .columns([link::Column::Code, link::Column::SourceLabel])
            .filter(link::Column::GuildId.eq(guild_id))
            .filter(link::Column::SourceLabel.is_not_null())
            .into_tuple::<(String, String)>()
            .all(db);
        let newcomers = profile::Entity::find()
            .select_only()
            .columns([
                profile::Column::AccountCreatedAt,
                profile::Column::GuildJoinedAt,
                profile::Column::GuildLeftAt,
                profile::Column::OnboardingCompletedAt,
            ])
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(profile::Column::IsBot.eq(false))
            .filter(profile::Column::GuildJoinedAt.gte(from))
            .filter(profile::Column::GuildJoinedAt.lt(over))
            .limit(MOST_ARRIVALS)
            .into_tuple::<Newcomer>()
            .all(db);
        // The bots are counted each day: Discord's own count holds them.
        let bots = day::Entity::find()
            .select_only()
            .column(day::Column::TotalBots)
            .filter(day::Column::GuildId.eq(guild_id))
            .order_by_desc(day::Column::DateKey)
            .into_tuple::<i32>()
            .one(db);
        let (server, read) = tokio::join!(discord_server(guild_id), async {
            tokio::try_join!(
                days(db, guild_id, range.keys()),
                days(db, guild_id, range.previous_keys()),
                arrivals,
                brought_before,
                labels,
                newcomers,
                bots,
            )
        });
        let (server, answered) = server;
        let server = (*server).as_ref();
        let (now, before, arrivals, brought_before, labels, newcomers, bots) = read?;

        // A day without a line keeps the members of the day before.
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

        let labels: HashMap<&str, &str> = labels
            .iter()
            .map(|(code, label)| (code.as_str(), label.as_str()))
            .collect();
        let vanity = server.and_then(|server| server.vanity_url_code.as_deref());
        let vanity = vanity.filter(|code| !code.is_empty());
        let mut sources: [Came; 4] = Default::default();
        let mut links: HashMap<&str, ByLink<'_>> = HashMap::new();
        let mut inviters: HashMap<&str, ByInviter<'_>> = HashMap::new();
        for (code, inviter, tag, joined_at, left_at) in &arrivals {
            let stays = left_at.is_none();
            let code = code.as_deref().filter(|code| !code.is_empty());
            let source = match code {
                None => 3,
                Some(code) if vanity == Some(code) => 1,
                Some(code) if labels.get(code).is_some_and(|label| !label.is_empty()) => 2,
                Some(_) => 0,
            };
            sources[source].add(stays);
            if let Some(code) = code {
                let link = links.entry(code).or_insert_with(|| ByLink {
                    inviter: inviter.as_deref(),
                    inviter_tag: tag.as_deref(),
                    came: Came::default(),
                });
                link.came.add(stays);
            }
            if let Some(inviter) = inviter.as_deref().filter(|id| !id.is_empty()) {
                let brought = inviters.entry(inviter).or_insert_with(|| ByInviter {
                    tag: tag.as_deref(),
                    ..Default::default()
                });
                brought.came.add(stays);
                if left_at.is_some_and(|left_at| left_within_a_day(*joined_at, left_at)) {
                    brought.left_at_once += 1;
                }
            }
        }
        let arrived = arrivals.len() as i64;

        let mut links: Vec<(&str, ByLink<'_>)> = links.into_iter().collect();
        links.sort_by(|(code, one), (other_code, other)| {
            let by_joined = other.came.joined.cmp(&one.came.joined);
            by_joined.then_with(|| code.cmp(other_code))
        });
        let links: Vec<Value> = links
            .into_iter()
            .take(SHOWN_LINKS)
            .map(|(code, link)| {
                json!({
                    "code": code,
                    "label": labels.get(code),
                    "inviterId": link.inviter,
                    "inviterTag": link.inviter_tag,
                    "joined": link.came.joined,
                    "stayed": link.came.stayed,
                    "retention": link.came.retention(),
                    "isVanity": vanity == Some(code),
                })
            })
            .collect();

        let mut inviters: Vec<(&str, ByInviter<'_>)> = inviters.into_iter().collect();
        inviters.sort_by(|(id, one), (other_id, other)| {
            let by_joined = other.came.joined.cmp(&one.came.joined);
            by_joined.then_with(|| id.cmp(other_id))
        });
        inviters.truncate(SHOWN_INVITERS);
        let ids: Vec<&str> = inviters.iter().map(|(id, _)| *id).collect();
        let who = known_members(db, guild_id, &ids, AVATAR_SIZE).await?;
        let brought_before: HashMap<String, i64> = brought_before.into_iter().collect();
        let inviters: Vec<Value> = inviters
            .into_iter()
            .map(|(id, brought)| {
                let known = who.get(id);
                let name = known.and_then(|known| known.shown_name().or(known.account_name()));
                let picture = known.and_then(|known| {
                    let is_here = known.shown_here().is_some();
                    let chosen = known.picture().map(str::to_owned);
                    chosen.or_else(|| is_here.then(|| usual_picture(id)))
                });
                json!({
                    "userId": id,
                    "name": name.or(brought.tag),
                    "avatarUrl": picture,
                    "joined": brought.came.joined,
                    "previous": brought_before.get(id).copied().unwrap_or(0),
                    "stayed": brought.came.stayed,
                    "retention": brought.came.retention(),
                    "left24h": brought.left_at_once,
                })
            })
            .collect();

        let mut ages = [0_i64; AGES.len()];
        let (mut welcomed, mut left_at_once) = (0_i64, 0_i64);
        for (created_at, joined_at, left_at, welcomed_at) in &newcomers {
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
        let ages: Vec<Value> = AGES
            .iter()
            .zip(ages)
            .map(|((name, _), count)| json!({ "key": name, "count": count }))
            .collect();
        // Without that screen nobody has a date: a 0 % would look like a
        // problem.
        let has_screening = server.is_some_and(|server| {
            let features = &server.protection.features;
            features.iter().any(|feature| feature == SCREENING)
        });
        let welcome = (has_screening || welcomed > 0)
            .then(|| json!({ "completed": welcomed, "rate": share(welcomed, came) }));

        let member_count = server.and_then(|server| server.member_count).map(|count| {
            let bots = if with_bots { 0 } else { bots.unwrap_or(0) };
            (count - i64::from(bots)).max(0)
        });
        // Discord doesn't tell which arrivals a tag brings: those without a
        // source are shown beside the holders.
        let unknown = sources[3].joined;
        let tag = holders.first().zip(holders.last()).map(|(first, last)| {
            json!({
                "holders": last,
                "gained": last - first,
                "unknownJoins": unknown,
                "unknownShare": share(unknown, arrived),
                "daysMeasured": holders.len(),
            })
        });
        let sources: Vec<Value> = SOURCES
            .iter()
            .zip(&sources)
            .map(|(name, came)| {
                json!({ "kind": name, "joined": came.joined, "retention": came.retention() })
            })
            .collect();
        let read = json!({
            "range": range.shown(),
            "memberCount": member_count,
            "series": series,
            "tag": tag,
            "sources": { "tracked": arrived, "kinds": sources, "links": links },
            "inviters": inviters,
            "newcomers": {
                "joined": came,
                "accountAge": { "known": ages_known, "buckets": ages },
                "onboarding": welcome,
                "left24h": { "count": left_at_once, "rate": share(left_at_once, came) },
            },
        });
        Ok((read, answered))
    })
    .await
}
