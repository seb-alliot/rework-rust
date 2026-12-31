//! The score of the day just over, each night on every server (`pulse-snapshot`). It is
//! worked out in `guild_analytics`, which the page of the score asks too.
use runique::{
    chrono::{TimeDelta, Timelike},
    chrono_tz::Europe::Paris,
    prelude::*,
};

use super::servers_here;
use crate::consent;
use base_bot::presence;
use discord_shared::checks::failures::Failed;
use entities_measures::pulse_snapshot::{Column, Entity};
use guild_analytics::pulse::{MODEL_VERSION, score_days};

/// On the clocks of Paris. The tasks are planned on the clock of the machine: this one
/// starts every hour and only goes on at that one.
const HOUR: u32 = 3;
/// The days the history shows: scored by an older model, they are scored again.
const SHOWN_DAYS: i64 = 30;
/// Between two servers.
const PAUSE: Duration = Duration::from_millis(200);

pub async fn score_everywhere(engine: &AEngine) -> Result<(), Failed> {
    if Utc::now().with_timezone(&Paris).hour() != HOUR {
        return Ok(());
    }
    let yesterday = Utc::now().date_naive() - TimeDelta::days(1);
    let mut outdated = outdated_days(&engine.db).await.unwrap_or_else(|error| {
        tracing::error!(%error, "anciens scores non relus, seule la veille est notée");
        HashMap::new()
    });
    for guild_id in servers_here() {
        if presence::is_blocked() {
            return Ok(());
        }
        if !consent::is_given(engine, &guild_id).await {
            continue;
        }
        // The oldest first: each day compares to those before.
        let mut days = outdated.remove(&guild_id).unwrap_or_default();
        days.retain(|day| *day < yesterday);
        days.push(yesterday);
        score_days(&engine.db, &guild_id, &days).await;
        tokio::time::sleep(PAUSE).await;
    }
    Ok(())
}

/// The days of each server an older model scored, the oldest first.
async fn outdated_days(db: &ADb) -> Result<HashMap<String, Vec<NaiveDate>>, DbErr> {
    let first = Utc::now().date_naive() - TimeDelta::days(SHOWN_DAYS);
    let lines: Vec<(String, String)> = search!(Entity =>
        DateKey gte first.to_string(), ModelVersion lt MODEL_VERSION, asc DateKey)
    .into_select()
    .select_only()
    .columns([Column::GuildId, Column::DateKey])
    .into_tuple()
    .all(db)
    .await?;
    let mut days: HashMap<String, Vec<NaiveDate>> = HashMap::new();
    for (guild_id, day) in lines {
        if let Ok(day) = day.parse() {
            days.entry(guild_id).or_default().push(day);
        }
    }
    Ok(days)
}
