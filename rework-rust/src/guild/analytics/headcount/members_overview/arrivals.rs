//! The newcomers, by day and by where they come from.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::DAY_MILLISECONDS;
use crate::share;
use entities_measures::guild_daily_stat as day;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "day::Entity")]
pub(super) struct Day {
    date_key: String,
    total_members: i32,
    total_humans: i32,
    pub(super) members_joined: i32,
    pub(super) members_left: i32,
    pub(super) peak_online: i32,
    pub(super) online_members: i32,
    pub(super) tag_holders: Option<i32>,
}

impl Day {
    pub(super) fn members(&self, with_bots: bool) -> i32 {
        if with_bots || self.total_humans == 0 {
            self.total_members
        } else {
            self.total_humans
        }
    }
}

pub(super) async fn days(
    db: &ADb,
    guild_id: &str,
    (start, end): (String, String),
) -> Result<HashMap<String, Day>, DbErr> {
    let days = day::Entity::find()
        .filter(day::Column::GuildId.eq(guild_id))
        .filter(day::Column::DateKey.gte(start))
        .filter(day::Column::DateKey.lte(end))
        .into_partial_model::<Day>()
        .all(db)
        .await?;
    Ok(days
        .into_iter()
        .map(|day| (day.date_key.clone(), day))
        .collect())
}

/// Those who came, and among them those still there.
#[derive(Default)]
pub(super) struct Came {
    pub(super) joined: i64,
    pub(super) stayed: i64,
}

impl Came {
    pub(super) fn add(&mut self, stays: bool) {
        self.joined += 1;
        self.stayed += i64::from(stays);
    }

    pub(super) fn retention(&self) -> Option<f64> {
        share(self.stayed, self.joined)
    }
}

/// The code, the inviter, their tag, then when the member came and left.
pub(super) type Arrival = (
    Option<String>,
    Option<String>,
    Option<String>,
    NaiveDateTime,
    Option<NaiveDateTime>,
);

/// The newcomers, counted by the database.
#[derive(Default)]
pub(super) struct Newcomers {
    pub(super) came: i64,
    /// Those whose account was younger than each limit of `AGES`: each count
    /// holds the ones before it.
    pub(super) younger: [i64; 4],
    /// Those whose account has a known age.
    pub(super) aged: i64,
    pub(super) welcomed: i64,
    pub(super) left_at_once: i64,
}

/// What the arrivals of a link are counted under.
pub(super) struct ByLink<'a> {
    pub(super) inviter: Option<&'a str>,
    pub(super) inviter_tag: Option<&'a str>,
    pub(super) came: Came,
}

#[derive(Default)]
pub(super) struct ByInviter<'a> {
    pub(super) tag: Option<&'a str>,
    pub(super) came: Came,
    pub(super) left_at_once: i64,
}

pub(super) fn left_within_a_day(joined_at: NaiveDateTime, left_at: NaiveDateTime) -> bool {
    (left_at - joined_at).num_milliseconds() < DAY_MILLISECONDS
}
