//! `GET /analytics/activity/breakdown`: the messages or the voice of each
//! day, shared between the five busiest channels or categories, the rest
//! together.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::{
    axum::{body::Body, http},
    prelude::*,
};

use super::counters::{By, Counter, Metric, rows};
use crate::{
    Asked, discord_server, enter_to_read, kept_if, kept_or_read,
    reading::{
        periods::{Range, day_of_key, days_between, each_day, key, text_asked},
        scope::Scope,
    },
};
use base::{bot::relay::forward_to_bot, common::web::response::Failure};
use guild_core::access::InGuild;

const SHOWN: usize = 5;
const KEPT_SECONDS: u64 = 120;

/// What one channel or one category did, day by day.
struct Group {
    /// `None` for the channels without a category.
    id: Option<String>,
    values: Vec<i64>,
    total: i64,
}

#[derive(Serialize)]
pub struct ShownActivityBreakdown<'a> {
    pub available: bool,
    pub dates: Vec<String>,
    pub groups: Vec<ActivityGroup<'a>>,
    pub other: Vec<i64>,
}

#[derive(Serialize)]
pub struct ActivityGroup<'a> {
    pub id: Option<&'a str>,
    pub name: Option<&'a String>,
    pub total: i64,
    pub values: &'a [i64],
}

/// `GET /analytics/activity/breakdown?dimension=&metric=`. Filtered by role,
/// tag or tenure, it is the bot's to answer.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    if scope.is_by_group {
        return Ok(forward_to_bot(request).await);
    }
    let metric = Metric::asked(&asked);
    let by_category = text_asked(&asked, "dimension") == Some("category");
    let cache_key = format!(
        "guild:{guild_id}:analytics:breakdown:{}:{}:{}",
        scope.cache_key(&range),
        metric.name(),
        if by_category { "category" } else { "channel" }
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let days: Vec<String> = each_day(range.start, range.end)
            .into_iter()
            .map(key)
            .collect();
        let Some(counter) = Counter::of_channels(metric, &scope) else {
            let nothing = json!({ "available": false, "dates": days, "groups": [], "other": [] });
            return kept_if(&nothing, scope.is_certain);
        };
        let sums = counter.sums(guild_id, &scope, &range.keys(), &[By::Channel, By::Day]);
        let sums: Vec<(String, String, i64)> = rows(db, &sums).await?;
        let (server, answered) = discord_server(guild_id).await;
        let server = (*server).as_ref();

        // A thread counts for its channel. Each channel is looked up once.
        let mut group_of: HashMap<&str, usize> = HashMap::new();
        let mut groups: Vec<Group> = Vec::new();
        for (channel_id, day, value) in &sums {
            let place = *group_of.entry(channel_id.as_str()).or_insert_with(|| {
                let channel = server.map_or(channel_id.as_str(), |server| {
                    server.channel_around(channel_id)
                });
                let id = if by_category {
                    server
                        .and_then(|server| server.channel(channel)?.parent_id())
                        .map(str::to_string)
                } else {
                    Some(channel.to_string())
                };
                if let Some(place) = groups.iter().position(|group| group.id == id) {
                    return place;
                }
                groups.push(Group {
                    id,
                    values: vec![0; days.len()],
                    total: 0,
                });
                groups.len() - 1
            });
            let group = &mut groups[place];
            group.total += value;
            let place = day_of_key(day)
                .and_then(|day| usize::try_from(days_between(range.start, day) - 1).ok());
            if let Some(point) = place.and_then(|place| group.values.get_mut(place)) {
                *point += value;
            }
        }
        groups.retain(|group| group.total > 0);
        groups.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.id.cmp(&b.id)));

        let mut other = vec![0_i64; days.len()];
        for group in groups.iter().skip(SHOWN) {
            for (sum, value) in other.iter_mut().zip(&group.values) {
                *sum += value;
            }
        }
        let groups: Vec<_> = groups
            .iter()
            .take(SHOWN)
            .map(|group| {
                let channel = server.and_then(|server| server.channel(group.id.as_deref()?));
                ActivityGroup {
                    id: group.id.as_deref(),
                    name: channel.map(|channel| &channel.name),
                    total: group.total,
                    values: &group.values,
                }
            })
            .collect();
        let read = ShownActivityBreakdown {
            available: true,
            dates: days,
            groups,
            other,
        };
        kept_if(&read, answered && scope.is_certain)
    })
    .await
}
