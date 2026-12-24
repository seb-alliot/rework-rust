//! What moves the score, and the alerts of a day: how each is said, and the page
//! where to act on it.
mod alerts;

use runique::prelude::Serialize;

use super::answer::{Factor, Scores};
use pages_core::dashboard::shared::{
    figures::measures::Score,
    page::page_links::link_to,
    writing::translated_texts::{change_in, decimal, percent, text, text_with},
};

pub use alerts::{Advice, alert_text};

/// A part of the score.
pub struct Dimension {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub color: &'static str,
    /// What it counts for, in percent.
    pub weight: u8,
    pub of: fn(&Scores) -> f64,
}

pub static DIMENSIONS: [Dimension; 5] = [
    Dimension {
        id: "activity",
        label: "pulse_sub_activity",
        description: "pulse_dim_desc_activity",
        icon: "message-circle",
        color: "var(--series-2)",
        weight: 25,
        of: |scores| scores.activity_score,
    },
    Dimension {
        id: "engagement",
        label: "pulse_sub_engagement",
        description: "pulse_dim_desc_engagement",
        icon: "users",
        color: "var(--series-3)",
        weight: 25,
        of: |scores| scores.engagement_score,
    },
    Dimension {
        id: "growth",
        label: "pulse_sub_growth",
        description: "pulse_dim_desc_growth",
        icon: "trending-up",
        color: "var(--series-4)",
        weight: 20,
        of: |scores| scores.growth_score,
    },
    Dimension {
        id: "moderation",
        label: "pulse_sub_moderation",
        description: "pulse_dim_desc_moderation",
        icon: "shield",
        color: "var(--series-5)",
        weight: 15,
        of: |scores| scores.moderation_score,
    },
    Dimension {
        id: "health",
        label: "pulse_sub_health",
        description: "pulse_dim_desc_health",
        icon: "activity",
        color: "var(--series-6)",
        weight: 15,
        of: |scores| scores.health_score,
    },
];

/// How a factor's value is written.
#[derive(Clone, Copy)]
enum Unit {
    Messages,
    Minutes,
    Percent,
    /// With its sign.
    GrowthPerDay,
    PerDay,
    PerHundred,
    Count,
}

struct Meaning {
    key: &'static str,
    label: &'static str,
    unit: Unit,
    page: &'static str,
}

const fn measure_meaning(
    key: &'static str,
    label: &'static str,
    unit: Unit,
    page: &'static str,
) -> Meaning {
    Meaning {
        key,
        label,
        unit,
        page,
    }
}

const FACTORS: &[Meaning] = &[
    measure_meaning(
        "messages",
        "pulse_f_messages",
        Unit::Messages,
        "/analytics/messages",
    ),
    measure_meaning("voice", "pulse_f_voice", Unit::Minutes, "/analytics/voice"),
    measure_meaning(
        "participation",
        "pulse_f_participation",
        Unit::Percent,
        "/analytics/members",
    ),
    measure_meaning(
        "voiceParticipation",
        "pulse_f_voice_participation",
        Unit::Percent,
        "/analytics/voice",
    ),
    measure_meaning(
        "depth",
        "pulse_f_depth",
        Unit::Messages,
        "/analytics/engagement",
    ),
    measure_meaning(
        "stickiness",
        "pulse_f_stickiness",
        Unit::Percent,
        "/analytics/engagement",
    ),
    measure_meaning(
        "responses",
        "pulse_f_responses",
        Unit::Percent,
        "/analytics/responses",
    ),
    measure_meaning(
        "netGrowth",
        "pulse_f_net_growth",
        Unit::GrowthPerDay,
        "/analytics/growth",
    ),
    measure_meaning("churn", "pulse_f_churn", Unit::PerDay, "/analytics/churn"),
    measure_meaning(
        "sanctions",
        "pulse_f_sanctions",
        Unit::PerHundred,
        "/security/sanctions",
    ),
    measure_meaning(
        "toxicity",
        "pulse_f_toxicity",
        Unit::Percent,
        "/security/aegis",
    ),
    measure_meaning(
        "channels",
        "pulse_f_channels",
        Unit::Percent,
        "/channel-health",
    ),
    measure_meaning(
        "ticketResolution",
        "pulse_f_ticket_resolution",
        Unit::Percent,
        "/tickets",
    ),
    measure_meaning(
        "ticketBacklog",
        "pulse_f_ticket_backlog",
        Unit::Count,
        "/tickets",
    ),
];

impl Unit {
    fn written(self, value: f64) -> String {
        let rate = |digits| percent(value * 100.0, digits);
        let with = |unit, number: String| text_with(unit, &[("n", &number)]);
        match self {
            Self::Messages => with("pulse_u_msg", decimal(value, 1)),
            Self::Minutes => with("pulse_u_min", decimal(value, 1)),
            Self::Percent => rate(1),
            Self::GrowthPerDay => {
                let sign = if value > 0.0 { "+" } else { "" };
                with("pulse_u_per_day", format!("{sign}{}", rate(2)))
            }
            Self::PerDay => with("pulse_u_per_day", rate(2)),
            Self::PerHundred => with("pulse_u_per100", decimal(value * 100.0, 1)),
            Self::Count => decimal(value, 0),
        }
    }
}

#[derive(Serialize)]
pub struct Reason {
    label: String,
    /// The value, and what is usual.
    detail: String,
    impact: String,
    tone: &'static str,
    score: Score,
    weight: String,
    href: String,
}

impl Reason {
    pub fn of(factor: &Factor, guild_id: &str) -> Self {
        let known = FACTORS.iter().find(|known| known.key == factor.key);
        let written = |value| match known {
            Some(known) => known.unit.written(value),
            None => decimal(value, 1),
        };
        let value = written(factor.value);
        let score = Score::of(factor.score.round() as i64);
        Self {
            label: known.map_or_else(|| factor.key.clone(), |known| text(known.label)),
            detail: match factor.reference {
                None => value,
                Some(reference) => text_with(
                    if factor.reference_kind == "server" {
                        "pulse_factor_vs_server"
                    } else {
                        "pulse_factor_vs_typical"
                    },
                    &[("value", &value), ("reference", &written(reference))],
                ),
            },
            impact: change_in(factor.impact, "anx_unit_points", "value"),
            tone: if factor.impact > 0.0 {
                "success"
            } else if factor.impact < 0.0 {
                "danger"
            } else {
                "neutral"
            },
            weight: text_with(
                "pulse_factor_weight",
                &[
                    ("score", &score.value.to_string()),
                    ("pct", &decimal(factor.weight * 100.0, 0)),
                ],
            ),
            score,
            href: link_to(guild_id, known.map_or("/analytics", |known| known.page)),
        }
    }
}

pub fn level_of(severity: &str) -> &'static str {
    match severity {
        "danger" => "danger",
        "warning" => "warning",
        "success" => "success",
        _ => "info",
    }
}
