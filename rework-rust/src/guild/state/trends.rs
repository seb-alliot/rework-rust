//! The last days of a server in figures.
use chrono::{Days, Local};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use entities_measures::guild_daily_stat::{self, Model as Day};

/// The days of the trends, today included.
const TREND_DAYS: u64 = 7;

/// The keys of the last days in `guild_daily_stats`, the oldest first: the bot
/// writes them in its own time zone.
pub fn last_days() -> Vec<String> {
    let today = Local::now().date_naive();
    (0..TREND_DAYS)
        .rev()
        .filter_map(|ago| today.checked_sub_days(Days::new(ago)))
        .map(|day| day.format("%Y-%m-%d").to_string())
        .collect()
}

pub async fn stats(
    db: &ADb,
    guild_id: &str,
    days: &[String],
) -> Result<Vec<guild_daily_stat::Model>, DbErr> {
    search!(guild_daily_stat::Entity => GuildId eq guild_id, DateKey in (days))
        .all(db)
        .await
}

/// The trends of `days`, empty unless `shown`. A day without figures counts for
/// nothing.
pub fn analytics(days: &[String], stats: &[Day], automations: usize, shown: bool) -> Value {
    let trend = |read: fn(&Day) -> i32| -> Vec<i32> {
        days.iter()
            .filter(|_| shown)
            .map(|day| {
                stats
                    .iter()
                    .find(|stat| stat.date_key == *day)
                    .map_or(0, read)
            })
            .collect()
    };
    let messages = trend(|day| day.messages_count);
    json!({
        "activityTrend": messages,
        "messagesTrend": messages,
        "voiceTrend": trend(|day| day.voice_minutes),
        "joinsTrend": trend(|day| day.members_joined),
        "leavesTrend": trend(|day| day.members_left),
        "sanctionsTrend": trend(|day| day.sanctions_count),
        "totalAutomations": if shown { automations } else { 0 },
        "healthStatus": 100,
    })
}
