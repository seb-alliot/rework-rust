//! The newcomers who got a version.
use chrono::NaiveDate;
use runique::{prelude::*, utils::aliases::ADb};

use super::DAYS_FOLLOWED;
use entities_channels::welcome_experiment_assignment as assignment;
use entities_measures::member_daily_stat as daily;
use entities_servers::member_profile as profile;
use guild_core::network::data_server;

const DAY: i64 = 86_400_000;

const WEEK: i64 = 7;

/// What "wrote in their first week" is measured with.
const ACTIVATED: &str = "activated_d7";

const MOST_NEWCOMERS: u64 = 50_000;

/// The members asked for in one request.
const MEMBERS_AT_ONCE: usize = 5_000;

/// What became of a newcomer since they got their version.
pub(super) struct Newcomer {
    pub(super) version: String,
    /// In milliseconds, as the day they arrived.
    arrived_at: i64,
    arrived_on: NaiveDate,
    left_at: Option<i64>,
    /// The messages of each day since, the day of arrival being 0.
    messages: HashMap<i64, i64>,
}

impl Newcomer {
    /// Whether they were still there `days` after; `None` while it is too
    /// early to tell.
    fn stayed(&self, days: i64, now: i64) -> Option<bool> {
        let deadline = self.arrived_at + days * DAY;
        (deadline <= now).then(|| self.left_at.is_none_or(|left_at| left_at > deadline))
    }

    /// Whether they wrote in their first `days`.
    fn wrote_within(&self, days: i64, now: i64) -> Option<bool> {
        (self.arrived_at + days * DAY <= now)
            .then(|| (0..days).any(|day| self.messages.get(&day).is_some_and(|count| *count > 0)))
    }

    pub(super) fn succeeded(&self, metric: &str, now: i64) -> Option<bool> {
        match metric {
            ACTIVATED => self.wrote_within(WEEK, now),
            "retained_d1" => self.stayed(1, now),
            "retained_d30" => self.stayed(30, now),
            _ => self.stayed(WEEK, now),
        }
    }
}

/// The newcomers of a test, with when they left and what they wrote.
pub(super) async fn newcomers_of(
    db: &ADb,
    guild_id: &str,
    experiment_id: &str,
) -> Result<Vec<Newcomer>, DbErr> {
    let given: Vec<(String, String, NaiveDateTime)> = assignment::Entity::find()
        .select_only()
        .columns([
            assignment::Column::UserId,
            assignment::Column::VariantKey,
            assignment::Column::AssignedAt,
        ])
        .filter(assignment::Column::ExperimentId.eq(experiment_id))
        .limit(MOST_NEWCOMERS)
        .into_tuple()
        .all(db)
        .await?;
    let Some(first_day) = given.iter().map(|(.., arrived)| arrived.date()).min() else {
        return Ok(Vec::new());
    };
    let first_day = first_day.format("%Y-%m-%d").to_string();
    let mut newcomers: HashMap<String, Newcomer> = given
        .into_iter()
        .map(|(user_id, version, arrived)| {
            let newcomer = Newcomer {
                version,
                arrived_at: arrived.and_utc().timestamp_millis(),
                arrived_on: arrived.date(),
                left_at: None,
                messages: HashMap::new(),
            };
            (user_id, newcomer)
        })
        .collect();

    // The profiles are kept on the server whose data this one uses; the daily
    // counts stay on each server.
    let data_id = data_server(db, guild_id).await;
    let user_ids: Vec<String> = newcomers.keys().cloned().collect();
    for user_ids in user_ids.chunks(MEMBERS_AT_ONCE) {
        let left = profile::Entity::find()
            .select_only()
            .columns([profile::Column::UserId, profile::Column::GuildLeftAt])
            .filter(profile::Column::GuildId.eq(data_id.as_str()))
            .filter(profile::Column::UserId.is_in(user_ids.iter().map(String::as_str)))
            .into_tuple::<(String, Option<NaiveDateTime>)>()
            .all(db);
        let written = daily::Entity::find()
            .select_only()
            .columns([
                daily::Column::UserId,
                daily::Column::DateKey,
                daily::Column::MessagesCount,
            ])
            .filter(daily::Column::GuildId.eq(guild_id))
            .filter(daily::Column::UserId.is_in(user_ids.iter().map(String::as_str)))
            .filter(daily::Column::DateKey.gte(first_day.as_str()))
            .filter(daily::Column::MessagesCount.gt(0))
            .into_tuple::<(String, String, i32)>()
            .all(db);
        let (left, written) = tokio::try_join!(left, written)?;

        for (user_id, left_at) in left {
            let (Some(newcomer), Some(left_at)) = (newcomers.get_mut(&user_id), left_at) else {
                continue;
            };
            let left_at = left_at.and_utc().timestamp_millis();
            // A departure before the arrival measured belongs to a former stay.
            if left_at >= newcomer.arrived_at {
                newcomer.left_at = Some(left_at);
            }
        }
        for (user_id, day, count) in written {
            let day = NaiveDate::parse_from_str(&day, "%Y-%m-%d").ok();
            let (Some(newcomer), Some(day)) = (newcomers.get_mut(&user_id), day) else {
                continue;
            };
            let day = (day - newcomer.arrived_on).num_days();
            if (0..DAYS_FOLLOWED).contains(&day) {
                *newcomer.messages.entry(day).or_default() += i64::from(count);
            }
        }
    }
    Ok(newcomers.into_values().collect())
}

/// The messages sent on average in the first seven days, to one decimal, by
/// the newcomers arrived at least a week ago.
pub(super) fn messages_first_week(newcomers: &[&Newcomer], now: i64) -> Option<f64> {
    let sent: Vec<i64> = newcomers
        .iter()
        .filter(|one| one.arrived_at + WEEK * DAY <= now)
        .map(|one| (0..WEEK).filter_map(|day| one.messages.get(&day)).sum())
        .collect();
    if sent.is_empty() {
        return None;
    }
    let average = sent.iter().sum::<i64>() as f64 / sent.len() as f64;
    Some((average * 10.0 + 0.5).floor() / 10.0)
}
