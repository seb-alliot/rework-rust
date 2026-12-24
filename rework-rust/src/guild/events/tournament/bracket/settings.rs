//! The settings of a tournament.
use runique::prelude::{Serialize, serde_json::Value};

use base::common::web::sent_values::number;

const FORMATS: [&str; 3] = ["SINGLE", "DOUBLE", "GROUPS"];

const BEST_OF: [u32; 4] = [1, 3, 5, 7];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Settings {
    pub format: &'static str,
    pub best_of: u32,
    /// Of the final (the grand final of a double elimination); `None` for
    /// the same as the rest.
    pub final_best_of: Option<u32>,
    /// The score of each set is written, not only the sets won.
    pub set_detail: bool,
    pub third_place: bool,
    /// 1 for players alone; beyond, teams of that size, captain included.
    pub team_size: i32,
    pub group_count: i32,
    /// Qualified from each group for the finals; 0 when the groups are all.
    pub group_qualifiers: i32,
    /// 0 for no limit.
    pub max_entries: i32,
}

/// A whole number within `lowest..=highest`, `usual` for anything else.
fn whole_number_within(value: Option<&Value>, lowest: i32, highest: i32, usual: i32) -> i32 {
    match number(value) {
        Some(sent) if sent.fract() == 0.0 => {
            sent.clamp(f64::from(lowest), f64::from(highest)) as i32
        }
        _ => usual,
    }
}

pub(super) fn best_of(value: Option<&Value>) -> Option<u32> {
    let sent = number(value)?;
    BEST_OF.into_iter().find(|known| f64::from(*known) == sent)
}

/// Reads `Event.config.tournament`, filled by the editor: anything missing or
/// wrong takes its usual value.
pub(crate) fn settings_in(config: Option<&Value>) -> Settings {
    let sent = config.and_then(|config| config.get("tournament"));
    let of = |name: &str| sent.and_then(|sent| sent.get(name));
    let is_set = |name: &str| of(name).and_then(Value::as_bool) == Some(true);
    let format = of("format").and_then(Value::as_str);
    Settings {
        format: FORMATS
            .into_iter()
            .find(|known| Some(*known) == format)
            .unwrap_or("SINGLE"),
        best_of: best_of(of("bestOf")).unwrap_or(3),
        final_best_of: best_of(of("finalBestOf")),
        set_detail: is_set("setDetail"),
        third_place: is_set("thirdPlace"),
        team_size: whole_number_within(of("teamSize"), 1, 10, 1),
        group_count: whole_number_within(of("groupCount"), 1, 16, 2),
        group_qualifiers: whole_number_within(of("groupQualifiers"), 0, 8, 2),
        max_entries: whole_number_within(of("maxEntries"), 0, 256, 0),
    }
}
