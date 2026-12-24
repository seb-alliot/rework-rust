//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedCurve {
    pub date_key: String,
    pub messages: i64,
    pub voice_minutes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCategorySheet<'a> {
    pub range: Value,
    pub id: String,
    pub name: &'a str,
    pub kpis: ShownCategorySheetCategorySheetKpis,
    pub daily: Vec<VoiceDayOfCategory>,
    pub series: ShownCategorySheetCategorySheetSeries,
    pub voice_history_days: u32,
    pub channels: Vec<Value>,
    pub top_members: Vec<BusiestMember<'a>>,
}

#[derive(Serialize)]
pub struct ShownCategorySheetCategorySheetSeries {
    pub current: Vec<ListedCurve>,
    pub previous: Vec<ListedCurve>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCategorySheetCategorySheetKpis {
    pub messages: ShownCategorySheetCategorySheetKpisMessages,
    pub voice_minutes: ShownCategorySheetCategorySheetKpisVoiceMinutes,
    pub active_members: usize,
    pub message_share: ShownCategorySheetCategorySheetKpisMessageShare,
    pub voice_share: f64,
}

#[derive(Serialize)]
pub struct ShownCategorySheetCategorySheetKpisMessageShare {
    pub value: f64,
    pub previous: f64,
}

#[derive(Serialize)]
pub struct ShownCategorySheetCategorySheetKpisVoiceMinutes {
    pub value: i64,
    pub previous: i64,
}

#[derive(Serialize)]
pub struct ShownCategorySheetCategorySheetKpisMessages {
    pub value: i64,
    pub previous: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BusiestMember<'a> {
    pub user_id: &'a str,
    pub name: Option<&'a str>,
    pub avatar_url: Option<String>,
    pub messages: i64,
    pub voice_minutes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceDayOfCategory {
    pub date_key: String,
    pub text_only: usize,
    pub voice_only: usize,
    pub both: usize,
}
