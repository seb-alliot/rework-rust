//! What this page answers, as sent in JSON.
use runique::prelude::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodComparisonAnswer<'a> {
    pub mode: &'a str,
    pub offset: i64,
    pub ranges: PeriodComparisonRanges,
    pub this_week: Totals,
    pub last_week: Totals,
    pub last_week_to_date: Totals,
    pub active_members: PeriodComparisonActiveMembers,
    pub changes: ShownChanges,
    pub changes_to_date: ShownChanges,
    pub daily: Vec<ComparedDay>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodComparisonActiveMembers {
    pub current: i64,
    pub previous_to_date: i64,
}

#[derive(Serialize)]
pub struct PeriodComparisonRanges {
    pub current: PeriodComparisonRangesCurrent,
    pub previous: PeriodComparisonRangesPrevious,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodComparisonRangesPrevious {
    pub start: String,
    pub end: String,
    pub to_date_end: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodComparisonRangesCurrent {
    pub start: String,
    pub end: String,
    pub elapsed_days: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparedDay {
    pub index: i64,
    pub current_key: Option<String>,
    pub previous_key: Option<String>,
    pub current: Option<FiguresOfDay>,
    pub previous: Option<FiguresOfDay>,
}

/// All zero for a day the server has no line for.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiguresOfDay {
    pub messages: i32,
    pub voice_minutes: i32,
    pub joins: i32,
    pub leaves: i32,
    pub sanctions: i32,
    pub active_members: i32,
    pub peak_online: i32,
}

/// What a server did over some days.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub messages: i64,
    pub voice_minutes: i64,
    pub joins: i64,
    pub leaves: i64,
    pub sanctions: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownChanges {
    pub messages_change: i64,
    pub voice_change: i64,
    pub joins_change: i64,
    pub leaves_change: i64,
    pub sanctions_change: i64,
}
