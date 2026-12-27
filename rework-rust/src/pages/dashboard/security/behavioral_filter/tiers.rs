//! The tiers of the score, with what they would have caught.
use runique::prelude::*;

use super::{
    Stats,
    panel::{THRESHOLDS, whole_number_in},
};
use page_settings_cards::Config;
use tools::writing::translated_texts::{text, text_with};

/// The tallest band, in pixels.
const TALLEST: f64 = 76.0;

/// The thresholds, over what the last 14 days scored.
#[derive(Serialize)]
pub(super) struct Tiers {
    sliders: Vec<Slider>,
    /// Empty when nothing was scored.
    bands: Vec<ShownBand>,
    counts: Counts,
    projection: String,
}

#[derive(Serialize)]
struct Slider {
    name: &'static str,
    tier: &'static str,
    label: String,
    help: String,
    value: i64,
}

#[derive(Serialize)]
struct ShownBand {
    from: i64,
    count: u64,
    height: String,
    tooltip: String,
    /// The tier it falls in: `ban`, `timeout`, `delete`, `log` or `none`.
    tier: &'static str,
}

/// What the thresholds would have done; the page counts it again as they move.
#[derive(Serialize)]
struct Counts {
    log: u64,
    delete: u64,
    timeout: u64,
    ban: u64,
}

impl Tiers {
    pub(super) fn of(config: &Config, stats: Option<&Stats>) -> Self {
        let scored = stats.filter(|stats| stats.total > 0);
        let bands = scored.map_or_else(Vec::new, |stats| shown_bands(config, stats));
        let counted = |tier: &str| {
            let bands = bands.iter().filter(|band| band.tier == tier);
            bands.map(|band| band.count).sum()
        };
        let sliders = THRESHOLDS.map(|(name, tier, label)| Slider {
            name,
            tier,
            label: text(label),
            help: text(&format!("{label}_help")),
            value: whole_number_in(config, name),
        });
        Self {
            sliders: sliders.into(),
            counts: Counts {
                log: counted("log"),
                delete: counted("delete"),
                timeout: counted("timeout"),
                ban: counted("ban"),
            },
            projection: scored.map_or_else(String::new, |stats| {
                text_with("asp_projection", &[("total", &stats.total.to_string())])
            }),
            bands,
        }
    }
}

fn shown_bands(config: &Config, stats: &Stats) -> Vec<ShownBand> {
    let most = stats.histogram.iter().map(|band| band.count).max();
    let most = most.unwrap_or(1).max(1) as f64;
    let bands = stats.histogram.iter().map(|band| {
        let reached = THRESHOLDS
            .iter()
            .rfind(|(name, ..)| band.from >= whole_number_in(config, name));
        let height = (band.count as f64 / most * TALLEST).max(2.0);
        ShownBand {
            from: band.from,
            count: band.count,
            height: format!("{height:.1}"),
            tooltip: text_with(
                "asp_band_tooltip",
                &[
                    ("count", &band.count.to_string()),
                    ("from", &band.from.to_string()),
                    ("to", &band.to.to_string()),
                ],
            ),
            tier: reached.map_or("none", |(_, tier, _)| *tier),
        }
    });
    bands.collect()
}
