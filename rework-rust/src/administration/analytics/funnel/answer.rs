//! What the dashboard reads of the funnel.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::{Reached, Step};
use crate::{Unmeasured, percent};

/// A place visitors come from, under the name of its kind.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Place<'a> {
    Source(&'a str),
    Content(&'a str),
}

/// What is counted at a place before an installation.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum First {
    Visits(i64),
    Clicks(i64),
}

#[derive(Serialize)]
pub(super) struct PlaceCounts {
    #[serde(flatten)]
    pub(super) first: First,
    pub(super) joins: i64,
    pub(super) paid: i64,
}

#[derive(Serialize)]
pub(super) struct ListedPlace<'a> {
    #[serde(flatten)]
    pub(super) place: Place<'a>,
    #[serde(flatten)]
    pub(super) counts: PlaceCounts,
    #[serde(rename = "conversionRate")]
    pub(super) conversion_rate: f64,
}

/// The places visitors come from, in a list and by name.
pub(super) fn places<'a>(
    places: &'a BTreeMap<String, Reached>,
    place: fn(&'a str) -> Place<'a>,
    first: fn(i64) -> First,
) -> (Vec<ListedPlace<'a>>, BTreeMap<&'a str, PlaceCounts>) {
    let counts = |reached: &Reached| PlaceCounts {
        first: first(reached.first),
        joins: reached.joins,
        paid: reached.paid,
    };
    let list = places.iter().map(|(name, reached)| ListedPlace {
        place: place(name),
        counts: counts(reached),
        conversion_rate: percent(reached.paid, reached.joins),
    });
    let by_name = places
        .iter()
        .map(|(name, reached)| (name.as_str(), counts(reached)));
    (list.collect(), by_name.collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Range {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) is_realtime: bool,
}

#[derive(Serialize)]
pub(super) struct Comparison {
    pub(super) steps: Vec<Step>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FunnelAnswer<'a> {
    pub(super) range: Range,
    pub(super) steps: Vec<Step>,
    pub(super) by_source: Vec<ListedPlace<'a>>,
    pub(super) by_content: Vec<ListedPlace<'a>>,
    pub(super) sources: BTreeMap<&'a str, PlaceCounts>,
    pub(super) contents: BTreeMap<&'a str, PlaceCounts>,
    pub(super) campaigns: Unmeasured,
    /// Only when the period before is asked too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) comparison: Option<Comparison>,
}
