//! The figures several pages show in tiles, bars or cards.
use runique::prelude::Serialize;

use crate::dashboard::shared::writing::translated_texts::text;

/// As `components/analytics/kpi_tile.html` takes it.
#[derive(Serialize)]
pub struct KpiTile {
    pub label: String,
    pub value: String,
    pub hint: String,
}

impl KpiTile {
    /// `label`: the name of its text.
    pub fn new(label: &str, value: String, hint: String) -> Self {
        Self {
            label: text(label),
            value,
            hint,
        }
    }
}

/// As the `stat` component takes it.
#[derive(Serialize)]
pub struct Stat {
    pub label: String,
    pub value: String,
    pub icon: &'static str,
    pub tone: &'static str,
}

/// As `components/analytics/bar_list.html` takes it.
#[derive(Serialize)]
pub struct BarShare {
    pub label: String,
    pub value_label: String,
    pub percent: i64,
}

/// Who wears the server's tag, as `tag_joins_card` takes it.
#[derive(Serialize)]
pub struct TagJoins {
    pub holders_label: String,
    pub holders_value: String,
    pub gained_label: String,
    pub gained_value: String,
    pub unknown_label: String,
    pub unknown_value: String,
    pub unknown_hint: String,
    pub days_text: String,
}
