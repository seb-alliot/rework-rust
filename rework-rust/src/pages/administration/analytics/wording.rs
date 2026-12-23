//! How the statistics write an amount, a share and a delay, and the lines of
//! their rankings.
use runique::{prelude::Serialize, translation::current_lang};

use crate::pages::{
    administration::figures::{NOTHING, share},
    dashboard::shared::{
        measures::Change,
        translated_texts::{counted, duration, number, text_with},
    },
};

/// The shortest bar still seen, in percents.
const SHORTEST: f64 = 1.5;
const EUROS: &str = "cns_an_euros";

/// `1 234,50 €`, or `€1,234.50`.
pub fn euros(cents: i64) -> String {
    let size = cents.unsigned_abs();
    let mark = if current_lang().code() == "fr" {
        ','
    } else {
        '.'
    };
    let whole = number((size / 100) as i64);
    let written = text_with(EUROS, &[("n", &format!("{whole}{mark}{:02}", size % 100))]);
    format!("{}{written}", if cents < 0 { "-" } else { "" })
}

/// `1 234 €`, of a value already in euros.
pub fn whole_euros(euros: f64) -> String {
    text_with(EUROS, &[("n", &number(euros.round() as i64))])
}

/// `12,0 %`, always with its decimal.
pub fn exact_percent(value: f64) -> String {
    share(value, 100.0, 1)
}

/// `12 installations`, whose texts are `{name}_one` and `{name}_many`; the one
/// writes its `{n}` too.
pub fn count_of(count: i64, name: &str) -> String {
    counted(count, &format!("{name}_one"), &format!("{name}_many")).replace("{n}", &number(count))
}

/// `40 s`, `1 min 05`, `2 h 05`, or a dash for no time at all.
pub fn time_spent(ms: f64) -> String {
    if ms <= 0.0 {
        return NOTHING.to_string();
    }
    let seconds = (ms / 1000.0).round() as i64;
    if !(60..3600).contains(&seconds) {
        return duration(seconds as f64);
    }
    text_with(
        "cns_an_minutes_seconds",
        &[
            ("minutes", &number(seconds / 60)),
            ("seconds", &format!("{:02}", seconds % 60)),
        ],
    )
}

/// How `now` moved since the period before, when it was read.
pub fn moved(now: i64, before: Option<i64>) -> Option<Change> {
    before.map(|before| Change::since(now as f64, before as f64))
}

/// A line of `components/analytics/bar_list.html`.
#[derive(Serialize)]
pub struct Line {
    label: String,
    sub: String,
    value_label: String,
    /// The length of its bar.
    percent: f64,
    /// That of the list when it has none.
    color: Option<&'static str>,
    #[serde(skip)]
    value: f64,
}

impl Line {
    pub fn new(label: String, value: f64, said: String) -> Self {
        Self {
            label,
            sub: String::new(),
            value_label: said,
            percent: 0.0,
            color: None,
            value,
        }
    }

    /// The same for a count, written as it is.
    pub fn count(label: String, count: i64) -> Self {
        Self::new(label, count as f64, number(count))
    }

    pub fn sub(self, sub: String) -> Self {
        Self { sub, ..self }
    }
}

/// `lines`, the largest first.
pub fn largest_first(mut lines: Vec<Line>) -> Vec<Line> {
    lines.sort_by(|one, other| other.value.total_cmp(&one.value));
    lines
}

/// The bars of `lines` against the largest.
pub fn drawn(lines: Vec<Line>) -> Vec<Line> {
    let most = lines.iter().map(|line| line.value).fold(1.0, f64::max);
    drawn_against(lines, most)
}

/// The same against `most`.
pub fn drawn_against(lines: Vec<Line>, most: f64) -> Vec<Line> {
    lines
        .into_iter()
        .map(|line| Line {
            percent: (line.value / most * 100.0).clamp(SHORTEST, 100.0),
            ..line
        })
        .collect()
}
