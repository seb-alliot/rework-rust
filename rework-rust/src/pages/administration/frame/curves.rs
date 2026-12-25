//! A curve of the console: its colors, its drawings, and the card it is in.
use runique::prelude::*;

use tools::{
    figures::{
        charts::{self, Chart, Layer},
        measures::PageTab,
    },
    writing::translated_texts::{number, signed, text},
};

pub const BLUE: &str = "var(--series-1)";

pub const ORANGE: &str = "var(--series-2)";

pub const GREEN: &str = "var(--series-3)";

pub const YELLOW: &str = "var(--series-4)";

pub const DRAWINGS: [(&str, &str); 2] = [("line", "cns_drawing_line"), ("bar", "cns_drawing_bar")];

#[derive(Serialize)]
pub struct Drawn {
    name: &'static str,
    is_shown: bool,
    chart: Chart,
}

/// The card of a curve, shown when its figure is picked.
#[derive(Serialize)]
pub struct Card {
    pub name: &'static str,
    pub title: String,
    pub is_shown: bool,
    pub drawings: Vec<PageTab>,
    /// None without two days to draw.
    pub charts: Vec<Drawn>,
}

/// The links from one drawing to the other, `picked` being shown.
pub fn drawings(picked: &str, link: impl Fn(&'static str) -> String) -> Vec<PageTab> {
    DRAWINGS
        .iter()
        .map(|(drawing, label)| PageTab {
            label: text(label),
            icon: "",
            href: link(drawing),
            active: *drawing == picked,
        })
        .collect()
}

impl Drawn {
    /// `layers` over `names` in each of the drawings, `picked` being shown.
    pub fn each(
        names: &[String],
        layers: impl Fn() -> Vec<Layer>,
        written: &dyn Fn(f64) -> String,
        picked: &str,
    ) -> Vec<Self> {
        DRAWINGS
            .iter()
            .map(|(name, _)| {
                let draw = if *name == "bar" {
                    charts::grouped
                } else {
                    charts::lines
                };
                Self {
                    name,
                    is_shown: *name == picked,
                    chart: draw(names.to_vec(), layers(), written),
                }
            })
            .collect()
    }
}

/// `+0` too, as for a gain.
pub fn signed_or_zero(value: i64) -> String {
    if value == 0 {
        "+0".to_string()
    } else {
        signed(value)
    }
}

pub fn whole_number_text(value: f64) -> String {
    number(value.round() as i64)
}
