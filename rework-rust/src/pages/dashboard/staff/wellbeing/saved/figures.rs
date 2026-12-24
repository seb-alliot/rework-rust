//! The figures of the review.
use runique::prelude::*;

/// The cell in figures, as the bot counts them: nothing a case holds.
#[derive(Deserialize)]
pub struct Review {
    pub stats: CaseFigures,
    #[serde(default)]
    pub load: Vec<ReferentLoad>,
    pub profiles: Option<FileFigures>,
    /// The active cases in each step the cell added.
    #[serde(default)]
    pub stages: Vec<Counted>,
    /// The active cases under each tag of the cell.
    #[serde(default)]
    pub tags: Vec<Counted>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseFigures {
    pub opened_last30: i64,
    pub closed_last30: i64,
    pub active: i64,
    pub critical_unassigned: i64,
    /// By category id, in the order the bot met them.
    #[serde(deserialize_with = "in_the_order_sent")]
    pub active_by_category: Vec<(String, i64)>,
    /// By reason; `UNSPECIFIED` for the cases closed without one.
    #[serde(default)]
    pub closed_by_reason: HashMap<String, i64>,
    /// From a report sent on Discord to its first referent.
    pub median_triage_hours: Option<i64>,
    pub months: Vec<MonthFigures>,
}

/// `month`: `2026-12`.
#[derive(Deserialize)]
pub struct MonthFigures {
    pub month: String,
    pub opened: i64,
    pub closed: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferentLoad {
    pub user_id: String,
    pub active: i64,
    pub critical: i64,
    pub overloaded: bool,
}

/// The files of notes: numbers only.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileFigures {
    pub people: i64,
    pub notes: i64,
    pub sensitive: i64,
    pub expiring_soon: i64,
}

#[derive(Deserialize)]
pub struct Counted {
    pub label: String,
    pub count: i64,
}

/// A JSON object as its pairs, in the order they were written.
fn in_the_order_sent<'de, D>(deserializer: D) -> Result<Vec<(String, i64)>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct Pairs;
    impl<'de> serde::de::Visitor<'de> for Pairs {
        type Value = Vec<(String, i64)>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an object of counts")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut pairs = Vec::with_capacity(map.size_hint().unwrap_or_default());
            while let Some(pair) = map.next_entry()? {
                pairs.push(pair);
            }
            Ok(pairs)
        }
    }
    deserializer.deserialize_map(Pairs)
}
