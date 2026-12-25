//! When a member talks: an hour by weekday grid, a day by day trend and how
//! regular they are.
use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate, TimeDelta, TimeZone, Timelike};
use chrono_tz::Tz;
use runique::{prelude::*, utils::aliases::ADb};

use super::MOST_MESSAGES;
use crate::member_file::member_profile::day_key;
use base::common::database::db::now;
use entities_measures::{member_daily_stat as daily, message_log as message};

const WEEKDAYS: usize = 7;
const HOURS: usize = 24;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    /// The messages of each hour, one line a weekday from Monday.
    heatmap: [[u32; HOURS]; WEEKDAYS],
    heatmap_total: usize,
    peak_hour: Option<usize>,
    peak_weekday: Option<usize>,
    pub daily_trend: Vec<Day>,
    active_days: usize,
    current_streak: u32,
    longest_streak: u32,
    total_messages: i64,
    total_voice_minutes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub date_key: String,
    pub messages: i64,
    pub voice_minutes: i64,
}

impl Day {
    fn is_active(&self) -> bool {
        self.messages > 0 || self.voice_minutes > 0
    }
}

pub async fn activity_of_member(
    db: &ADb,
    guild_id: &str,
    accounts: &[&str],
    days: i64,
    zone: Tz,
) -> Result<Activity, DbErr> {
    let since = now() - TimeDelta::days(days);
    let counters = daily::Entity::find()
        .select_only()
        .columns([
            daily::Column::DateKey,
            daily::Column::MessagesCount,
            daily::Column::VoiceMinutes,
        ])
        .filter(daily::Column::GuildId.eq(guild_id))
        .filter(daily::Column::UserId.is_in(accounts.iter().copied()))
        .filter(daily::Column::DateKey.gte(day_key(since.date())))
        .into_tuple::<(String, i32, i32)>()
        .all(db);
    let sent_at = message::Entity::find()
        .select_only()
        .column(message::Column::CreatedAt)
        .filter(message::Column::GuildId.eq(guild_id))
        .filter(message::Column::AuthorId.is_in(accounts.iter().copied()))
        .filter(message::Column::CreatedAt.gte(since))
        .limit(MOST_MESSAGES)
        .into_tuple::<NaiveDateTime>()
        .all(db);
    let (counters, sent_at) = tokio::try_join!(counters, sent_at)?;

    // Linked accounts may share a day: their counters add up.
    let mut by_day: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for (day, messages, voice_minutes) in counters {
        let counted = by_day.entry(day).or_default();
        counted.0 += i64::from(messages);
        counted.1 += i64::from(voice_minutes);
    }
    let daily_trend: Vec<Day> = by_day
        .into_iter()
        .map(|(date_key, (messages, voice_minutes))| Day {
            date_key,
            messages,
            voice_minutes,
        })
        .collect();

    let mut heatmap = [[0_u32; HOURS]; WEEKDAYS];
    let mut peak: Option<(usize, usize)> = None;
    let mut most = 0;
    for sent in &sent_at {
        // The hour on the reader's clock: the dates are kept in UTC.
        let local = zone.from_utc_datetime(sent);
        let weekday = local.weekday().num_days_from_monday() as usize;
        let hour = local.hour() as usize;
        heatmap[weekday][hour] += 1;
        if heatmap[weekday][hour] > most {
            most = heatmap[weekday][hour];
            peak = Some((weekday, hour));
        }
    }

    let active: Vec<&str> = daily_trend
        .iter()
        .filter(|day| day.is_active())
        .map(|day| day.date_key.as_str())
        .collect();
    let (current_streak, longest_streak) = streaks(&active, now().date());
    Ok(Activity {
        heatmap,
        heatmap_total: sent_at.len(),
        peak_hour: peak.map(|(_, hour)| hour),
        peak_weekday: peak.map(|(weekday, _)| weekday),
        active_days: active.len(),
        current_streak,
        longest_streak,
        total_messages: daily_trend.iter().map(|day| day.messages).sum(),
        total_voice_minutes: daily_trend.iter().map(|day| day.voice_minutes).sum(),
        daily_trend,
    })
}

/// The run of active days in a row that is still going, and the longest one.
/// `active` holds the days in order. A run that reaches neither today nor
/// yesterday is over: the member dropped out.
fn streaks(active: &[&str], today: NaiveDate) -> (u32, u32) {
    let days: Vec<Option<NaiveDate>> = active
        .iter()
        .map(|key| NaiveDate::parse_from_str(key, "%Y-%m-%d").ok())
        .collect();
    let Some(last) = days.last() else {
        return (0, 0);
    };
    let mut running = 1;
    let mut longest = 1;
    for pair in days.windows(2) {
        let follows = matches!(pair, [Some(day), Some(next)] if day.succ_opt() == Some(*next));
        running = if follows { running + 1 } else { 1 };
        longest = longest.max(running);
    }
    let is_going = last.is_some_and(|last| (today - last).num_days() <= 1);
    (if is_going { running } else { 0 }, longest)
}
