//! What this page answers, as sent in JSON.

use crate::reading::periods::ShownRange;
use runique::prelude::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCommands<'a> {
    pub range: ShownRange,
    pub totals: ShownCommandsTotals,
    pub daily: Vec<DayOfCommands>,
    pub commands: Vec<ListedCommandUse<'a>>,
    pub top_users: Vec<ListedCommandUser<'a>>,
    pub unused: Vec<&'a str>,
    pub all_time: Option<Vec<CommandUseCount>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCommandsTotals {
    pub uses: i64,
    pub previous_uses: i64,
    pub users: i64,
    pub previous_users: i64,
    pub commands: usize,
    pub error_rate: Option<f64>,
    pub avg_ms: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayOfCommands {
    pub date_key: String,
    pub uses: i64,
    pub previous: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedCommandUser<'a> {
    pub user_id: &'a str,
    pub name: Option<&'a String>,
    pub avatar_url: Option<&'a String>,
    pub uses: i64,
    pub commands: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedCommandUse<'a> {
    pub name: &'a str,
    pub uses: i64,
    pub previous: i64,
    pub users: i64,
    pub share: f64,
    pub error_rate: Option<f64>,
    pub avg_ms: Option<i64>,
    pub spark: Vec<i64>,
}

#[derive(Serialize)]
pub struct CommandUseCount {
    pub name: String,
    pub count: i64,
}
