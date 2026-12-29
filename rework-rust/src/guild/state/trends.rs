//! The last days of a server in figures.
use runique::chrono::{Days, Local};
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};

use entities_measures::guild_daily_stat;

/// The figures of a day the trends show.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild_daily_stat::Entity")]
pub struct Day {
    date_key: String,
    messages_count: i32,
    voice_minutes: i32,
    members_joined: i32,
    members_left: i32,
    sanctions_count: i32,
}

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

pub async fn stats(db: &ADb, guild_id: &str, days: &[String]) -> Result<Vec<Day>, DbErr> {
    search!(guild_daily_stat::Entity => GuildId eq guild_id, DateKey in (days))
        .into_select()
        .into_partial_model()
        .all(db)
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analytics {
    activity_trend: Vec<i32>,
    messages_trend: Vec<i32>,
    voice_trend: Vec<i32>,
    joins_trend: Vec<i32>,
    leaves_trend: Vec<i32>,
    sanctions_trend: Vec<i32>,
    total_automations: usize,
    health_status: u8,
}

/// The trends of `days`, empty unless `shown`. A day without figures counts for
/// nothing.
pub fn analytics(days: &[String], stats: &[Day], automations: usize, shown: bool) -> Analytics {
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
    Analytics {
        activity_trend: messages.clone(),
        messages_trend: messages,
        voice_trend: trend(|day| day.voice_minutes),
        joins_trend: trend(|day| day.members_joined),
        leaves_trend: trend(|day| day.members_left),
        sanctions_trend: trend(|day| day.sanctions_count),
        total_automations: if shown { automations } else { 0 },
        health_status: 100,
    }
}
