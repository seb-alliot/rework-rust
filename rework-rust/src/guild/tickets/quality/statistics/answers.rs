//! What this page answers, as sent in JSON.

use runique::prelude::{NaiveDate, Serialize};

use super::{
    agents::AgentStatistics,
    durations::Durations,
    queue::{Backlog, ObjectivesKept},
};
use base_writing::format::IsoDate;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDailyCurves {
    pub created: Vec<u32>,
    pub closed: Vec<u32>,
    pub first_response: Vec<Option<f64>>,
    pub resolution: Vec<Option<f64>>,
    pub satisfaction: Vec<Option<f64>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsAnswer<'a> {
    pub window: StatisticsWindow,
    pub daily: StatisticsDaily<'a>,
    pub previous: StatisticsPrevious,
    pub timezone: &'a str,
    pub volume: StatisticsVolume,
    pub first_response: Durations,
    pub resolution: Durations,
    pub sla: ObjectivesKept,
    pub satisfaction: StatisticsSatisfaction,
    pub backlog: Backlog,
    pub unanswered: StatisticsUnanswered,
    pub agents: Vec<AgentStatistics<'a>>,
    pub by_type: Vec<ListedByType<'a>>,
    pub by_tag: Vec<ListedByTag<'a>>,
}

#[derive(Serialize)]
pub struct StatisticsUnanswered {
    pub tickets: usize,
    pub reminders: i64,
}

#[derive(Serialize)]
pub struct StatisticsSatisfaction {
    pub average: Option<f64>,
    pub count: usize,
    pub distribution: [u32; 5],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsVolume {
    pub created: usize,
    pub closed: usize,
    pub by_day: Vec<VolumeOfDay>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsPrevious {
    pub created: usize,
    pub closed: usize,
    pub first_response_median: Option<f64>,
    pub resolution_median: Option<f64>,
    pub satisfaction: Option<f64>,
}

#[derive(Serialize)]
pub struct StatisticsDaily<'a> {
    pub dates: &'a [NaiveDate],
    pub current: ShownDailyCurves,
    pub previous: ShownDailyCurves,
}

#[derive(Serialize)]
pub struct StatisticsWindow {
    pub days: usize,
    pub from: IsoDate,
    pub to: IsoDate,
}

#[derive(Serialize)]
pub struct VolumeOfDay {
    pub date: NaiveDate,
    pub created: u32,
    pub closed: u32,
}

#[derive(Serialize)]
pub struct ListedByType<'a> {
    pub label: &'a str,
    pub count: usize,
    pub resolution: Durations,
}

#[derive(Serialize)]
pub struct ListedByTag<'a> {
    pub tag: &'a str,
    pub count: usize,
}
