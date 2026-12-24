//! The state of the server over the tabs.
use runique::prelude::*;

use super::{EXAMPLE, overview};
use crate::{
    answer::Pulse,
    reasons::{DIMENSIONS, Reason},
};
use pages_core::dashboard::shared::{
    figures::measures::{Figure, Score},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct Health {
    figures: Vec<Figure>,
    parts: Vec<Part>,
    has_reasons: bool,
}

/// A part of the score.
#[derive(Serialize)]
struct Part {
    label: String,
    description: String,
    icon: &'static str,
    score: Score,
    weight: String,
    reasons: Vec<Reason>,
}

#[derive(Serialize)]
pub(super) struct Locked {
    title: String,
    example: &'static str,
    offers: String,
}

impl Health {
    pub(super) fn of(pulse: &Pulse, guild_id: &str) -> Self {
        let points = overview::points_of(pulse);
        let before = points.len().checked_sub(2).map(|at| &points[at].metrics);
        let factors = pulse.current.factors.as_deref().unwrap_or_default();
        Self {
            figures: overview::figures_of(&pulse.metrics, before, true),
            has_reasons: !factors.is_empty(),
            parts: DIMENSIONS
                .iter()
                .map(|dimension| Part {
                    label: text(dimension.label),
                    description: text(dimension.description),
                    icon: dimension.icon,
                    score: Score::of((dimension.of)(&pulse.current.scores).round() as i64),
                    weight: text_with(
                        "pulse_dim_weight",
                        &[("pct", &dimension.weight.to_string())],
                    ),
                    reasons: factors
                        .iter()
                        .filter(|factor| factor.dimension == dimension.id)
                        .map(|factor| Reason::of(factor, guild_id))
                        .collect(),
                })
                .collect(),
        }
    }
}

impl Locked {
    pub(super) fn on(guild_id: &str) -> Self {
        Self {
            title: text_with("anx_tab_locked", &[("tab", &text("pulse_tab_predictions"))]),
            example: EXAMPLE,
            offers: link_to(guild_id, "/billing"),
        }
    }
}
