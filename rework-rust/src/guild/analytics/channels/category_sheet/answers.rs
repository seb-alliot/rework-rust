//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;

use crate::{channels::channel_tree::ChannelOfTree, reading::periods::ShownRange};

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
    pub range: ShownRange,
    pub id: String,
    pub name: &'a str,
    pub kpis: CategoryFigures,
    pub daily: Vec<VoiceDayOfCategory>,
    pub series: CategoryCurves,
    pub voice_history_days: u32,
    pub channels: Vec<ChannelOfTree<'a>>,
    pub top_members: Vec<BusiestMember>,
}

#[derive(Serialize)]
pub struct CategoryCurves {
    pub current: Vec<ListedCurve>,
    pub previous: Vec<ListedCurve>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryFigures {
    pub messages: Compared<i64>,
    pub voice_minutes: Compared<i64>,
    pub active_members: usize,
    pub message_share: Compared<f64>,
    pub voice_share: f64,
}

/// A figure of the period, beside the one before.
#[derive(Serialize)]
pub struct Compared<T> {
    pub value: T,
    pub previous: T,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BusiestMember {
    pub user_id: String,
    pub name: Option<String>,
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
