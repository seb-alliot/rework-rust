//! What this page answers, as sent in JSON.
use runique::prelude::Serialize;

use super::sources::{ListedLink, ShownInviter};
use crate::reading::periods::ShownRange;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMembersOverview<'a> {
    pub range: ShownRange,
    pub member_count: Option<i64>,
    pub series: Vec<MembersOfDay>,
    pub tag: Option<ShownServerTag>,
    pub sources: ShownMembersOverviewSources<'a>,
    pub inviters: Vec<ShownInviter>,
    pub newcomers: ShownArrivals<'a>,
}

/// The members of a day, beside those of the same day of the period before.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MembersOfDay {
    pub date_key: String,
    pub members: i32,
    pub joined: i32,
    pub left: i32,
    pub peak_online: i32,
    pub online_members: i32,
    pub tag_holders: Option<i32>,
    pub prev_members: i32,
    pub prev_joined: i32,
    pub prev_left: i32,
    pub prev_peak_online: i32,
    pub prev_online_members: i32,
}

#[derive(Serialize)]
pub struct ShownMembersOverviewSources<'a> {
    pub tracked: i64,
    pub kinds: Vec<ListedArrivalSource<'a>>,
    pub links: Vec<ListedLink<'a>>,
}

#[derive(Serialize)]
pub struct ListedArrivalSource<'a> {
    pub kind: &'a str,
    pub joined: i64,
    pub retention: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownServerTag {
    pub holders: i32,
    pub gained: i32,
    pub unknown_joins: i64,
    pub unknown_share: Option<f64>,
    pub days_measured: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownArrivals<'a> {
    pub joined: i64,
    pub account_age: ShownArrivalsAccountAge<'a>,
    pub onboarding: Option<ShownOnboarding>,
    pub left24h: ShownArrivalsLeft24h,
}

#[derive(Serialize)]
pub struct ShownArrivalsLeft24h {
    pub count: i64,
    pub rate: Option<f64>,
}

#[derive(Serialize)]
pub struct ShownArrivalsAccountAge<'a> {
    pub known: i64,
    pub buckets: Vec<ListedAccountAge<'a>>,
}

#[derive(Serialize)]
pub struct ShownOnboarding {
    pub completed: i64,
    pub rate: Option<f64>,
}

#[derive(Serialize)]
pub struct ListedAccountAge<'a> {
    pub key: &'a str,
    pub count: i64,
}
