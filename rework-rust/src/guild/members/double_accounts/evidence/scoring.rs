//! What the signals weigh together, out of 100.
// Bot: dc/scoring.ts.
use runique::prelude::*;
use runique::sea_orm::Condition;

use super::signals::{Family, Signal, family_of};
use entities_protection::dc_signal_weight::{Column, Entity};

/// What the decisions of the staff taught each signal to weigh, 1 for the others.
#[derive(Default)]
pub(super) struct Weights(HashMap<String, f64>);

impl Weights {
    /// Those of the server come before those of every server.
    pub async fn of(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let ours = Condition::any()
            .add(Column::GuildId.is_null())
            .add(Column::GuildId.eq(data_id));
        let mut rows: Vec<(Option<String>, String, f64)> = Entity::find()
            .filter(ours)
            .select_only()
            .columns([Column::GuildId, Column::SignalType, Column::Weight])
            .into_tuple()
            .all(db)
            .await?;
        rows.sort_by_key(|(server, ..)| server.is_some());
        let weights = rows.into_iter().map(|(_, kind, weight)| (kind, weight));
        Ok(Self(weights.collect()))
    }
}

pub(super) struct Score {
    pub total: i64,
    /// How many families of signals agree.
    pub families: usize,
    /// What their agreement multiplies the score by.
    pub agreement: f64,
}

/// In a family, the strongest signal counts whole and the others for little: they say the
/// same thing. Families that agree weigh more than their sum.
pub(super) fn score(signals: &[Signal], weights: &Weights) -> Score {
    const REPEATED: f64 = 0.3;

    let mut by_family: Vec<(Family, Vec<f64>)> = Vec::new();
    for signal in signals {
        let Some(family) = family_of(signal.kind) else {
            continue;
        };
        let weight = weights.0.get(signal.kind).copied().unwrap_or(1.0);
        let weighed = signal.score as f64 * weight;
        match by_family.iter_mut().find(|(known, _)| *known == family) {
            Some((_, scores)) => scores.push(weighed),
            None => by_family.push((family, vec![weighed])),
        }
    }
    let of_family = |scores: &[f64]| {
        let strongest = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let sum: f64 = scores.iter().sum();
        strongest + (sum - strongest) * REPEATED
    };
    let base: f64 = by_family.iter().map(|(_, scores)| of_family(scores)).sum();
    let agreement = match by_family.len() {
        4.. => 1.25,
        3 => 1.15,
        2 => 1.05,
        _ => 1.0,
    };
    Score {
        total: (base * agreement).round().clamp(0.0, 100.0) as i64,
        families: by_family.len(),
        agreement,
    }
}
