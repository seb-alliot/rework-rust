//! The statistics of a member's sheet, in four parts read on their own:
//! when they talk, how risky they are, where and with whom they talk, and
//! where they stand among the server's members.
//!
//! The messages come from the recorded ones, kept only when the server records
//! them; the totals and the ranking come from the profiles and the daily
//! counters, which are always fed.
mod activity;
mod ranking;
mod risk;
mod social;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{Servers, linked_accounts};
use base_database::data_server::data_server_of;
use entities_sanctions::sanction;
use entities_servers::guild;

/// The days covered unless asked otherwise, and the fewest and most of them.
const USUAL_DAYS: f64 = 90.0;
const FEWEST_DAYS: f64 = 7.0;
const MOST_DAYS: f64 = 90.0;

/// The messages read at most to draw a member's habits.
const MOST_MESSAGES: u64 = 20_000;

/// The days the dashboard asks for, kept within what the sheet covers.
pub fn days_in(sent: &str) -> i64 {
    let asked = sent.trim().parse::<f64>().ok();
    let asked = asked.filter(|days| days.is_finite() && *days != 0.0);
    asked.unwrap_or(USUAL_DAYS).clamp(FEWEST_DAYS, MOST_DAYS) as i64
}

/// What the server decided about its messages and its warnings.
#[derive(Clone, Copy, Default)]
struct Rules {
    records_messages: bool,
    weighs_warns: bool,
    /// A warning older than this many days no longer counts in the score.
    warns_fade_after: Option<i32>,
    counts_archived_warns: bool,
}

impl Rules {
    async fn of(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let rules: Option<(bool, bool, Option<i32>, bool)> = search!(guild::Entity =>
            Id eq guild_id)
        .into_select()
        .select_only()
        .columns([
            guild::Column::MessageLoggingEnabled,
            guild::Column::WarnWeightingEnabled,
            guild::Column::WarnDecayDays,
            guild::Column::CountArchivedInWarnScore,
        ])
        .into_tuple()
        .one(db)
        .await?;
        Ok(rules.map_or_else(Self::default, |rules| Self {
            records_messages: rules.0,
            weighs_warns: rules.1,
            warns_fade_after: rules.2,
            counts_archived_warns: rules.3,
        }))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Statistics {
    user_id: String,
    period: i64,
    timezone: &'static str,
    logging_enabled: bool,
    activity: activity::Activity,
    risk: risk::Risk,
    social: social::ShownRelationsOfMember,
    ranking: ranking::ShownRankingOfMember,
}

pub async fn statistics_of_member(
    db: &ADb,
    servers: Servers<'_>,
    user_id: &str,
    days: i64,
    zone: Tz,
) -> Result<Statistics, DbErr> {
    let (accounts, rules) = accounts_and_rules(db, servers, user_id).await?;
    let accounts: Vec<&str> = accounts.iter().map(String::as_str).collect();
    let (activity, risk, social, places) = tokio::try_join!(
        activity::activity_of_member(db, servers.own, &accounts, days, zone),
        risk_of_accounts(db, servers, &accounts, rules),
        social::relations_of_member(db, servers, &accounts, days),
        ranking::Places::of(db, servers.data, &accounts),
    )?;
    let ranking = places.shown(&activity.daily_trend, days);

    Ok(Statistics {
        user_id: user_id.to_string(),
        period: days,
        timezone: zone.name(),
        logging_enabled: rules.records_messages,
        activity,
        risk,
        social,
        ranking,
    })
}

/// How risky a member is, from 0 to 100, without the rest of their statistics.
// Bot: memberInsightsService.ts, `getMemberRiskLevel`.
pub async fn risk_level(db: &ADb, servers: Servers<'_>, user_id: &str) -> Result<u32, DbErr> {
    let (accounts, rules) = accounts_and_rules(db, servers, user_id).await?;
    let accounts: Vec<&str> = accounts.iter().map(String::as_str).collect();
    let risk = risk_of_accounts(db, servers, &accounts, rules).await?;
    Ok(risk.risk_level)
}

/// Linked accounts count as one member: a second account must not thin out their risk nor
/// their activity.
async fn accounts_and_rules(
    db: &ADb,
    servers: Servers<'_>,
    user_id: &str,
) -> Result<(Vec<String>, Rules), DbErr> {
    let (accounts, rules) = tokio::join!(
        linked_accounts::of_member_or_alone(db, servers.data, user_id),
        Rules::of(db, servers.own),
    );
    Ok((accounts, rules?))
}

/// The sanctions may be kept apart from the rest of the network.
async fn risk_of_accounts(
    db: &ADb,
    servers: Servers<'_>,
    accounts: &[&str],
    rules: Rules,
) -> Result<risk::Risk, DbErr> {
    let data_id = data_server_of(db, servers.own, sanction::Entity).await;
    risk::risk_of_member(db, &data_id, accounts, rules).await
}
