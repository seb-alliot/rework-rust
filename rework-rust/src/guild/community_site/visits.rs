//! `GET /analytics`: how much the site is visited, and what it brings to
//! the server: visitors, those who click "Join", those who arrive through
//! the site's invitation, and those still there a week later.
use chrono::{Days, NaiveDate, NaiveTime, Utc};
use runique::{prelude::*, utils::aliases::ADb};
use serde_json::{Value, json};

use super::{SiteMember, forbidden, refused};
use crate::{
    common::{db::now, request::non_empty, response::Failure},
    entities::{
        community_site as site, guild_invite, member_invite, site_daily_stat as stat,
        site_visitor as visitor,
    },
};

/// The days asked for without a number, and the most the statistics keep.
const USUAL_DAYS: i64 = 30;
const MOST_DAYS: i64 = 180;
const MOST_PAGES: usize = 20;
const MOST_REFERRERS: usize = 15;
const MOST_ARRIVALS: u64 = 50_000;
/// A member who stays that long counts as kept.
const KEPT_AFTER_DAYS: i64 = 7;
/// The name the "Join" button gives the invitations it makes
/// (`SITE_INVITE_SOURCE_LABEL` of the bot).
const SITE_INVITES: &str = "Site web";

/// Every visitor of a day, and those who clicked "Join".
const EVERYWHERE: &str = "all";
const JOINED: &str = "join";
const ON_A_PAGE: &str = "path:";

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    days: Option<String>,
}

/// `GET /analytics?days=`: the visits of the last days, next to the same
/// number of days before them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    if !member.view_stats {
        return Err(forbidden());
    }
    let Some(site) = &member.site else {
        return Err(refused(StatusCode::NOT_FOUND, "site_missing"));
    };
    let db = &engine.db;
    let site_id = site.id.as_str();

    let days = asked.days.as_deref().and_then(leading_number);
    let span = days
        .unwrap_or(USUAL_DAYS)
        .clamp(1, MOST_DAYS)
        .unsigned_abs();
    let last_day = Utc::now().date_naive();
    let first_day = last_day - Days::new(span - 1);
    let (from, to) = (first_day.to_string(), last_day.to_string());
    let before_to = (first_day - Days::new(1)).to_string();
    let before_from = (first_day - Days::new(span)).to_string();

    let visitors_in = |scope: &str, from: &str, to: &str| {
        visitor::Entity::find()
            .filter(visitor::Column::SiteId.eq(site_id))
            .filter(visitor::Column::Scope.eq(scope))
            .filter(visitor::Column::DateKey.between(from, to))
    };
    let (stats, by_day, by_page, views_before, visitors_before, clickers, arrivals) = tokio::try_join!(
        stat::Entity::find()
            .select_only()
            .columns([
                stat::Column::DateKey,
                stat::Column::Dimension,
                stat::Column::Key,
                stat::Column::Views,
            ])
            .filter(stat::Column::SiteId.eq(site_id))
            .filter(stat::Column::DateKey.between(from.as_str(), to.as_str()))
            .into_tuple::<(String, String, String, i32)>()
            .all(db),
        visitors_in(EVERYWHERE, &from, &to)
            .select_only()
            .column(visitor::Column::DateKey)
            .column_as(visitor::Column::Id.count(), "count")
            .group_by(visitor::Column::DateKey)
            .into_tuple::<(String, i64)>()
            .all(db),
        visitor::Entity::find()
            .select_only()
            .column(visitor::Column::Scope)
            .column_as(visitor::Column::Id.count(), "count")
            .filter(visitor::Column::SiteId.eq(site_id))
            .filter(visitor::Column::Scope.starts_with(ON_A_PAGE))
            .filter(visitor::Column::DateKey.between(from.as_str(), to.as_str()))
            .group_by(visitor::Column::Scope)
            .into_tuple::<(String, i64)>()
            .all(db),
        stat::Entity::find()
            .select_only()
            .column_as(stat::Column::Views.sum(), "views")
            .filter(stat::Column::SiteId.eq(site_id))
            .filter(stat::Column::Dimension.eq(EVERYWHERE))
            .filter(stat::Column::DateKey.between(before_from.as_str(), before_to.as_str()))
            .into_tuple::<Option<i64>>()
            .one(db),
        visitors_in(EVERYWHERE, &before_from, &before_to).count(db),
        visitors_in(JOINED, &from, &to).count(db),
        arrivals_since(db, site, first_day),
    )?;

    let mut views_by_day: HashMap<String, i64> = HashMap::new();
    let mut pages: HashMap<String, i64> = HashMap::new();
    let mut referrers: HashMap<String, i64> = HashMap::new();
    let mut devices: HashMap<String, i64> = HashMap::new();
    let mut joins: HashMap<String, i64> = HashMap::new();
    for (date, dimension, key, views) in stats {
        let (counted, under) = match dimension.as_str() {
            JOINED => (&mut joins, key),
            EVERYWHERE => (&mut views_by_day, date),
            "path" => (&mut pages, key),
            "referrer" => (&mut referrers, key),
            "device" => (&mut devices, key),
            _ => continue,
        };
        *counted.entry(under).or_default() += i64::from(views);
    }
    let visitors_by_day: HashMap<String, i64> = by_day.into_iter().collect();
    let visitors_by_page: HashMap<&str, i64> = by_page
        .iter()
        .map(|(scope, count)| (scope.strip_prefix(ON_A_PAGE).unwrap_or(scope), *count))
        .collect();

    let mut daily = Vec::new();
    let (mut views, mut visitors) = (0_i64, 0_i64);
    for offset in 0..span {
        let date = (first_day + Days::new(offset)).to_string();
        let seen = views_by_day.get(&date).copied().unwrap_or(0);
        let came = visitors_by_day.get(&date).copied().unwrap_or(0);
        views += seen;
        visitors += came;
        daily.push(json!({ "date": date, "views": seen, "visitors": came }));
    }

    let clicks: i64 = joins.values().sum();
    let sources: Vec<Value> = most_first(joins, usize::MAX)
        .into_iter()
        .map(|(source, clicks)| json!({ "source": source, "clicks": clicks }))
        .collect();
    let pages: Vec<Value> = most_first(pages, MOST_PAGES)
        .into_iter()
        .map(|(path, views)| {
            let visitors = visitors_by_page.get(path.as_str()).copied().unwrap_or(0);
            json!({ "path": path, "views": views, "visitors": visitors })
        })
        .collect();
    let referrers: Vec<Value> = most_first(referrers, MOST_REFERRERS)
        .into_iter()
        .map(|(host, views)| json!({ "host": host, "views": views }))
        .collect();
    let devices: Vec<Value> = most_first(devices, usize::MAX)
        .into_iter()
        .map(|(device, views)| json!({ "device": device, "views": views }))
        .collect();

    let report = json!({
        "from": from,
        "to": to,
        "funnel": {
            "visitors": visitors,
            "clickers": clickers,
            "clicks": clicks,
            "arrivals": arrivals.came,
            "eligible": arrivals.eligible,
            "retained": arrivals.kept,
            "attributable": arrivals.is_known,
            "sources": sources,
        },
        "totals": { "views": views, "visitors": visitors },
        "previous": {
            "views": views_before.flatten().unwrap_or(0),
            "visitors": visitors_before,
        },
        "daily": daily,
        "pages": pages,
        "referrers": referrers,
        "devices": devices,
    });
    Ok(Json(json!({ "report": report })).into_response())
}

/// The whole number `text` starts with, as the bot reads `days`: `12abc` is
/// twelve, and what starts with no digit is no number.
fn leading_number(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let (is_negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    if end == 0 {
        return None;
    }
    // Too long for a number: far beyond what is kept anyway.
    let number = digits[..end].parse::<i64>().unwrap_or(i64::MAX);
    Some(if is_negative { -number } else { number })
}

/// The `most` highest counts, the highest first; the name settles a tie.
fn most_first(counts: HashMap<String, i64>, most: usize) -> Vec<(String, i64)> {
    let mut counts: Vec<(String, i64)> = counts.into_iter().collect();
    counts.sort_by(|(a_name, a), (b_name, b)| b.cmp(a).then_with(|| a_name.cmp(b_name)));
    counts.truncate(most);
    counts
}

/// Those who joined through the site's invitations.
#[derive(Default)]
struct Arrivals {
    came: usize,
    /// Arrived long enough ago to tell whether they stayed.
    eligible: usize,
    kept: usize,
    /// `false` when no invitation tells the site's arrivals from the others.
    is_known: bool,
}

/// The arrivals since `first_day` through the invitations the "Join" button
/// made and the one the site was given, both on the server itself.
async fn arrivals_since(
    db: &ADb,
    site: &site::Model,
    first_day: NaiveDate,
) -> Result<Arrivals, DbErr> {
    let guild_id = site.guild_id.as_str();
    let mut codes: HashSet<String> = guild_invite::Entity::find()
        .select_only()
        .column(guild_invite::Column::Code)
        .filter(guild_invite::Column::GuildId.eq(guild_id))
        .filter(guild_invite::Column::SourceLabel.eq(SITE_INVITES))
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    if let Some(code) = site.settings.get("joinInviteCode").and_then(Value::as_str) {
        codes.insert(code.to_string());
    }
    if codes.is_empty() {
        return Ok(Arrivals::default());
    }

    let stays: Vec<(NaiveDateTime, Option<NaiveDateTime>)> = member_invite::Entity::find()
        .select_only()
        .columns([
            member_invite::Column::JoinedAt,
            member_invite::Column::LeftAt,
        ])
        .filter(member_invite::Column::GuildId.eq(guild_id))
        .filter(member_invite::Column::InviteCode.is_in(codes))
        .filter(member_invite::Column::JoinedAt.gte(first_day.and_time(NaiveTime::MIN)))
        .limit(MOST_ARRIVALS)
        .into_tuple()
        .all(db)
        .await?;

    let today = now();
    let long_enough = chrono::Duration::days(KEPT_AFTER_DAYS);
    let mut arrivals = Arrivals {
        came: stays.len(),
        is_known: true,
        ..Arrivals::default()
    };
    for (joined_at, left_at) in stays {
        if today - joined_at < long_enough {
            continue;
        }
        arrivals.eligible += 1;
        if left_at.is_none_or(|left_at| left_at - joined_at >= long_enough) {
            arrivals.kept += 1;
        }
    }
    Ok(arrivals)
}
