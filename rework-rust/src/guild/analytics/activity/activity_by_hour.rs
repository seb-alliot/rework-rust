//! `GET /analytics/activity/hourly`: the messages, the voice and the active
//! members hour by hour, at the wall clock of who looks at them.
use chrono::{NaiveDate, Utc};
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::activity_heatmap::{reading_zone, slot_of};
use crate::{
    Asked, enter_to_read, kept_if, kept_or_read,
    reading::{
        periods::{Range, day_of_key, each_day, key, moved, text_asked},
        scope::Scope,
    },
};
use base::common::web::response::Failure;
use entities_measures::guild_hourly_stat::{Column, Entity};
use guild_core::access::InGuild;

/// Beyond, a curve hour by hour can't be read.
const MOST_DAYS: i64 = 14;
const KEPT_SECONDS: u64 = 120;

#[derive(Clone, Copy, Default)]
struct Hour {
    messages: i64,
    voice: i64,
    active: i32,
}

/// `GET /analytics/activity/hourly?period=&tz=`. The hours are only counted
/// for the whole server: under a filter, `available` is false.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    let zone = reading_zone(db, guild_id, text_asked(&asked, "tz")).await?;
    if range.days > MOST_DAYS || scope.is_by_channel() || scope.is_by_member() {
        return Ok(Json(json!({
            "available": false,
            "timezone": zone.name(),
            "points": [],
            "prev": [],
        }))
        .into_response());
    }

    let cache_key = format!(
        "guild:{guild_id}:analytics:activity-hourly:{}:{}",
        scope.cache_key(&range),
        zone.name()
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        // One more day on each side: the time zone may move hours across.
        let stats = Entity::find()
            .filter(Column::GuildId.eq(guild_id))
            .filter(Column::DateKey.gte(key(moved(range.previous_start, -1))))
            .filter(Column::DateKey.lte(key(moved(range.end, 1))))
            .all(db)
            .await?;
        let mut hours: HashMap<(NaiveDate, usize), Hour> = HashMap::new();
        for stat in &stats {
            let instant = u32::try_from(stat.hour)
                .ok()
                .and_then(|hour| day_of_key(&stat.date_key)?.and_hms_opt(hour, 0, 0));
            let Some(instant) = instant else {
                continue;
            };
            let (day, _, hour) = slot_of(instant, zone);
            let sums = hours.entry((day, hour)).or_default();
            sums.messages += i64::from(stat.messages_count);
            sums.voice += i64::from(stat.voice_minutes);
            sums.active = sums.active.max(stat.active_members);
        }

        let hours_of = |start: NaiveDate, end: NaiveDate| {
            each_day(start, end)
                .into_iter()
                .flat_map(|day| (0..24_usize).map(move |hour| (day, hour)))
        };
        // The hours to come today aren't zeros.
        let (day, _, hour) = slot_of(Utc::now().naive_utc(), zone);
        let shown = |at: (NaiveDate, usize)| -> Value {
            let sums = hours.get(&at).copied().unwrap_or_default();
            json!({
                "key": format!("{} {:02}", key(at.0), at.1),
                "messages": sums.messages,
                "voiceMinutes": sums.voice,
                "activeMembers": sums.active,
            })
        };
        let points: Vec<Value> = hours_of(range.start, range.end)
            .filter(|at| *at <= (day, hour))
            .map(shown)
            .collect();
        let previous: Vec<Value> = hours_of(range.previous_start, range.previous_end)
            .take(points.len())
            .map(shown)
            .collect();
        kept_if(
            &json!({
                "available": true,
                "timezone": zone.name(),
                "points": points,
                "prev": previous,
            }),
            scope.is_certain,
        )
    })
    .await
}
