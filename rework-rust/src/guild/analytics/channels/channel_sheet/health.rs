//! Whether the channel is alive, by the limits the server chose, and the alerts
//! raised about it.
use runique::prelude::*;
use runique::sea_orm::ActiveEnum;

use super::{Reading, activity::Totals};
use crate::rounded;
use base_database::data_server::data_server;
use base_writing::format::IsoDate;
use entities_channels::{channel_health_alert as alert, channel_health_config as config};

const ALERTS_SHOWN: u64 = 10;

#[derive(Serialize)]
pub struct ShownHealth {
    pub configured: bool,
    pub excluded: bool,
    pub status: &'static str,
    pub metrics: Pace,
    pub thresholds: Option<Limits>,
    pub alerts: Vec<ShownAlert>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pace {
    pub avg_msg_per_day: f64,
    pub avg_msg_per_hour: f64,
    pub unique_authors_avg: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub overload_msg_per_hour: i32,
    pub overload_unique_users: i32,
    pub underused_msg_per_day: i32,
    pub underused_unique_users: i32,
    pub dead_msg_per_week: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAlert {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub confidence: i32,
    pub reason: Option<String>,
    pub created_at: IsoDate,
    pub resolved_at: Option<IsoDate>,
    pub resolved_by: Option<String>,
}

/// The verdict of the watch over the channels, by the same limits.
fn status(config: &config::Model, by_day: f64, authors: f64) -> &'static str {
    let by_hour = by_day / 24.0;
    let is_overloaded = by_hour >= f64::from(config.overload_msg_per_hour) / 24.0
        && authors >= f64::from(config.overload_unique_users);
    let is_underused = by_day <= f64::from(config.underused_msg_per_day)
        && authors <= f64::from(config.underused_unique_users);
    if is_overloaded {
        "OVERLOADED"
    } else if by_day <= f64::from(config.dead_msg_per_week) / 7.0 {
        "DEAD"
    } else if is_underused {
        "UNDERUSED"
    } else {
        "HEALTHY"
    }
}

pub(super) async fn read(of: Reading<'_>, totals: &Totals) -> Result<ShownHealth, DbErr> {
    let data_id = data_server(of.db, of.guild_id).await;
    let (config, alerts) = tokio::try_join!(
        search!(config::Entity => GuildId eq of.guild_id).first(of.db),
        search!(alert::Entity =>
            GuildId eq data_id, ChannelId eq of.channel_id, desc CreatedAt)
        .limit(ALERTS_SHOWN)
        .all(of.db),
    )?;
    let by_day = totals.messages as f64 / of.days as f64;
    let two_decimals = |number: f64| rounded(number * 100.0) / 100.0;
    let excluded = config
        .as_ref()
        .and_then(|config| config.excluded_channel_ids.as_ref())
        .is_some_and(|excluded| excluded.iter().any(|id| id == of.channel_id));
    Ok(ShownHealth {
        configured: config.as_ref().is_some_and(|config| config.enabled),
        excluded,
        status: config.as_ref().map_or("UNKNOWN", |config| {
            status(config, by_day, totals.unique_authors_avg)
        }),
        metrics: Pace {
            avg_msg_per_day: two_decimals(by_day),
            avg_msg_per_hour: two_decimals(by_day / 24.0),
            unique_authors_avg: totals.unique_authors_avg,
        },
        thresholds: config.map(|config| Limits {
            overload_msg_per_hour: config.overload_msg_per_hour,
            overload_unique_users: config.overload_unique_users,
            underused_msg_per_day: config.underused_msg_per_day,
            underused_unique_users: config.underused_unique_users,
            dead_msg_per_week: config.dead_msg_per_week,
        }),
        alerts: alerts
            .into_iter()
            .map(|alert| ShownAlert {
                id: alert.id,
                kind: alert.kind.to_value(),
                status: alert.status.to_value(),
                confidence: alert.confidence,
                reason: alert.reason,
                created_at: IsoDate(alert.created_at),
                resolved_at: alert.resolved_at.map(IsoDate),
                resolved_by: alert.resolved_by,
            })
            .collect(),
    })
}
