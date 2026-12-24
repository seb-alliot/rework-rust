//! What the bot answers about the revenue.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::{InvoiceShown, Move, SHORTEST, YEARLY};
use crate::{
    analytics::wording::{Line, euros},
    layout::figures::day,
};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// What `/api/admin/analytics/revenue` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Revenue {
    pub(super) mrr_cents: i64,
    pub(super) arr_cents: i64,
    pub(super) arpa_cents: i64,
    pub(super) collected_cents: i64,
    pub(super) paying_guilds: i64,
    pub(super) series: Vec<Day>,
    pub(super) waterfall: Moves,
    pub(super) by_interval: Intervals,
    pub(super) by_plan: BTreeMap<String, Paying>,
    pub(super) recent_invoices: Vec<Invoice>,
    pub(super) comparison: Option<Before>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) mrr_cents: i64,
    pub(super) collected_cents: i64,
    pub(super) paying_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Moves {
    pub(super) mrr_start_cents: i64,
    new_cents: i64,
    expansion_cents: i64,
    contraction_cents: i64,
    churn_cents: i64,
    pub(super) mrr_end_cents: i64,
}

#[derive(Deserialize)]
pub(super) struct Intervals {
    pub(super) month: Paying,
    pub(super) year: Paying,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Paying {
    pub(super) count: i64,
    pub(super) mrr_cents: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Invoice {
    guild_id: Option<String>,
    plan: String,
    interval: Option<String>,
    status: String,
    amount_paid_cents: i64,
    paid_at: Option<DateTime<Utc>>,
}

/// What changed since the period before.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Before {
    pub(super) collected_cents_delta: i64,
}

impl Moves {
    pub(super) fn shown(&self) -> Vec<Move> {
        let steps = [
            ("cns_an_rev_start", self.mrr_start_cents, "start"),
            ("cns_an_rev_new", self.new_cents, "gain"),
            ("cns_an_rev_upgrades", self.expansion_cents, "gain"),
            ("cns_an_rev_downgrades", self.contraction_cents, "loss"),
            ("cns_an_rev_cancelled", self.churn_cents, "loss"),
            ("cns_an_rev_end", self.mrr_end_cents, "end"),
        ];
        let most = steps.iter().map(|(_, cents, _)| *cents).fold(1, Ord::max);
        steps
            .into_iter()
            .map(|(label, cents, kind)| Move {
                label: text(label),
                value: match kind {
                    "gain" => format!("+{}", euros(cents)),
                    "loss" => format!("−{}", euros(cents)),
                    _ => euros(cents),
                },
                kind,
                width: (cents.abs() as f64 / most as f64 * 100.0)
                    .round()
                    .clamp(SHORTEST, 100.0),
            })
            .collect()
    }
}

impl Paying {
    pub(super) fn line(&self, label: String, sub: String) -> Line {
        Line::new(label, self.mrr_cents as f64, euros(self.mrr_cents)).sub(sub)
    }
}

impl Invoice {
    pub(super) fn shown(self) -> InvoiceShown {
        InvoiceShown {
            date: day(self.paid_at.as_ref()),
            rhythm: text(if self.interval.as_deref() == Some(YEARLY) {
                "cns_an_rev_yearly"
            } else {
                "cns_an_rev_monthly"
            }),
            guild_id: self.guild_id,
            plan: self.plan,
            amount: euros(self.amount_paid_cents),
            status: self.status,
        }
    }
}
