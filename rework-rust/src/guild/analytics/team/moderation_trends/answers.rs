//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use std::collections::BTreeMap;

use crate::reading::periods::ShownRange;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModerationReport<'a> {
    pub range: ShownRange,
    pub total: i64,
    pub previous_total: i64,
    pub by_type: ModerationReportByType<'a>,
    pub moderators: Vec<ListedModeratorTrend<'a>>,
    pub recidivism: ModerationReportRecidivism<'a>,
    pub report_delay: ReportDelay,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportDelay {
    pub reports: usize,
    pub median_sec: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModerationReportRecidivism<'a> {
    pub sanctioned: i64,
    pub repeat: i64,
    pub rate: Option<f64>,
    pub previous_rate: Option<f64>,
    pub offenders: Vec<ListedRepeatOffender<'a>>,
}

#[derive(Serialize)]
pub struct ModerationReportByType<'a> {
    pub dates: Vec<String>,
    pub series: Vec<SanctionTypeTrend<'a>>,
}

#[derive(Serialize)]
pub struct SanctionTypeTrend<'a> {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub total: i64,
    pub values: &'a [i64],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedRepeatOffender<'a> {
    pub user_id: &'a str,
    pub name: Option<&'a str>,
    pub count: i64,
    pub last: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedModeratorTrend<'a> {
    pub user_id: &'a str,
    pub name: Option<&'a str>,
    pub count: i64,
    pub previous: i64,
    pub types: BTreeMap<&'static str, i64>,
    pub share: f64,
}
