//! The tiers of the score, with what they would have caught.
use runique::prelude::*;

use super::{
    Stats,
    settings_parts::{Slider, THRESHOLDS, whole_number_in},
};
use page_settings_cards::Config;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// The thresholds, over what the last 14 days scored.
#[derive(Serialize)]
pub(super) struct Tiers {
    /// Empty when nothing was scored.
    bands: Vec<ShownBand>,
    projection: Vec<Projected>,
    total: String,
    sliders: Vec<Slider>,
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
struct Projected {
    tier: &'static str,
    label: String,
    count: u64,
}

pub(super) fn tiers(config: &Config, stats: Option<&Stats>) -> Tiers {
    let threshold = |name: &str| whole_number_in(config, name);
    let tier_of = |from: i64| match from {
        from if from >= threshold("banThreshold") => "ban",
        from if from >= threshold("timeoutThreshold") => "timeout",
        from if from >= threshold("deleteThreshold") => "delete",
        from if from >= threshold("logThreshold") => "log",
        _ => "none",
    };
    let scored = stats.filter(|stats| stats.total > 0);
    let bands = scored.map_or_else(Vec::new, |stats| {
        let most = stats
            .histogram
            .iter()
            .map(|band| band.count)
            .max()
            .unwrap_or(1)
            .max(1);
        stats
            .histogram
            .iter()
            .map(|band| ShownBand {
                from: band.from,
                count: band.count,
                height: format!(
                    "height: {:.1}px",
                    (band.count as f64 / most as f64 * 76.0).max(2.0)
                ),
                tooltip: text_with(
                    "asp_band_tooltip",
                    &[
                        ("count", &band.count.to_string()),
                        ("from", &band.from.to_string()),
                        ("to", &band.to.to_string()),
                    ],
                ),
                tier: tier_of(band.from),
            })
            .collect()
    });
    let counted = |tier: &str| {
        bands
            .iter()
            .filter(|band| band.tier == tier)
            .map(|band| band.count)
            .sum()
    };
    let projection = [
        ("log", "asp_proj_logged"),
        ("delete", "asp_proj_deleted"),
        ("timeout", "asp_proj_timed_out"),
        ("ban", "asp_proj_banned"),
    ]
    .into_iter()
    .map(|(tier, label)| Projected {
        tier,
        label: text(label),
        count: counted(tier),
    })
    .collect();
    Tiers {
        projection,
        total: scored.map_or_else(String::new, |stats| {
            text_with("asp_projection", &[("total", &stats.total.to_string())])
        }),
        bands,
        sliders: THRESHOLDS
            .into_iter()
            .map(|(name, tier, label)| Slider {
                name,
                tier,
                label: text(label),
                help: text(&format!("{label}_help")),
                value: threshold(name),
            })
            .collect(),
    }
}
