//! What this page answers, as sent in JSON.

use crate::quality::statistics::agents::AgentStatistics;
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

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
    pub daily: StatisticsDaily,
    pub previous: StatisticsPrevious,
    pub timezone: &'a str,
    pub volume: StatisticsVolume,
    pub first_response: Value,
    pub resolution: Value,
    pub sla: Value,
    pub satisfaction: StatisticsSatisfaction,
    pub backlog: Value,
    pub unanswered: StatisticsUnanswered,
    pub agents: Vec<AgentStatistics>,
    pub by_type: Vec<ListedByType>,
    pub by_tag: Vec<ListedByTag>,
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
pub struct StatisticsDaily {
    pub dates: Vec<String>,
    pub current: ShownDailyCurves,
    pub previous: ShownDailyCurves,
}

#[derive(Serialize)]
pub struct StatisticsWindow {
    pub days: usize,
    pub from: String,
    pub to: String,
}

#[derive(Serialize)]
pub struct VolumeOfDay {
    pub date: String,
    pub created: usize,
    pub closed: usize,
}

#[derive(Serialize)]
pub struct ListedByType {
    pub label: String,
    pub count: usize,
    pub resolution: Value,
}

#[derive(Serialize)]
pub struct ListedByTag {
    pub tag: String,
    pub count: usize,
}
