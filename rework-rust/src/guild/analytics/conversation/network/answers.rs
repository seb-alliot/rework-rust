//! What `GET /analytics/conversation/network` answers.
use runique::prelude::*;

use crate::reading::periods::ShownRange;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownNetwork<'a> {
    pub range: ShownRange,
    pub channel_ignored: bool,
    pub totals: Totals,
    pub groups: Vec<ShownGroup<'a>>,
    pub bridges: Vec<ShownBridge<'a>>,
    pub pairs: Vec<ShownPair<'a>>,
    pub isolated: Vec<Isolated<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub members: usize,
    pub links: usize,
    pub replies: i64,
    pub mentions: i64,
    /// The share of the links that go both ways.
    pub reciprocity: Option<f64>,
    pub active_members: usize,
    pub isolated_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Who<'a> {
    pub user_id: &'a str,
    pub name: Option<&'a str>,
    pub avatar_url: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGroup<'a> {
    pub id: &'a str,
    pub size: usize,
    pub internal_weight: i64,
    pub leaders: Vec<Who<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBridge<'a> {
    #[serde(flatten)]
    pub who: Who<'a>,
    pub groups: usize,
    pub outside_weight: i64,
}

#[derive(Serialize)]
pub struct ShownPair<'a> {
    pub a: Who<'a>,
    pub b: Who<'a>,
    pub replies: i64,
    pub mentions: i64,
    pub reciprocal: bool,
}

#[derive(Serialize)]
pub struct Isolated<'a> {
    #[serde(flatten)]
    pub who: Who<'a>,
    pub messages: i64,
}
