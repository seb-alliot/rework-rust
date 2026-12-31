//! From the signals found to a score. Two signals of the same family say much the same, and
//! several families that agree say more than their sum.
// Bot: spam/scoring.ts.
use runique::prelude::HashMap;

use super::{Family, Judged, Signal, Trust};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// What a second signal of the same family still counts for.
const NEXT_OF_FAMILY: f64 = 0.3;

pub struct Verdict {
    pub score: i32,
    /// The strongest first.
    pub signals: Vec<Signal>,
    /// What each family found gives.
    pub families: Vec<(Family, i32)>,
    /// What the score is multiplied by for the families that agree.
    pub agreement: f64,
    /// What is said, and by whom, is multiplied by this for a member who is believed.
    pub trust: f64,
}

pub(super) fn weigh(
    mut signals: Vec<Signal>,
    judged: &Judged<'_>,
    weights: &HashMap<String, f64>,
) -> Verdict {
    let is_trust_used = judged.settings.trust_enabled && !signals.is_empty();
    let trust = if is_trust_used {
        doubt_left(judged.trust)
    } else {
        1.0
    };
    // In the order they were found: the sums below are then those the bot always made.
    let mut by_family: Vec<(Family, Vec<f64>)> = Vec::new();
    for signal in &signals {
        let (name, family) = (signal.kind.name(), signal.kind.family());
        let weighed = f64::from(signal.score) * weights.get(name).copied().unwrap_or(1.0);
        // Being believed doesn't excuse how a message was sent: a stolen account is believed.
        let weighed = if family.follows_trust() {
            weighed * trust
        } else {
            weighed
        };
        match by_family.iter_mut().find(|(known, _)| *known == family) {
            Some((_, scores)) => scores.push(weighed),
            None => by_family.push((family, vec![weighed])),
        }
    }

    let mut base = 0.0;
    let mut families = Vec::with_capacity(by_family.len());
    for (family, mut scores) in by_family {
        scores.sort_by(|one, other| other.total_cmp(one));
        let mut scores = scores.into_iter();
        let strongest = scores.next().unwrap_or(0.0);
        let score = scores.fold(strongest, |sum, next| sum + next * NEXT_OF_FAMILY);
        families.push((family, score.round() as i32));
        base += score;
    }
    let agreement = match families.len() {
        0 | 1 => 1.0,
        2 => 1.07,
        3 => 1.18,
        _ => 1.3,
    };
    signals.sort_by_key(|signal| std::cmp::Reverse(signal.score));
    Verdict {
        score: (base * agreement).round().clamp(0.0, 100.0) as i32,
        signals,
        families,
        agreement,
        trust,
    }
}

/// From 1 for a stranger down to 0.4: whoever steals the account of a regular must still be
/// found.
fn doubt_left(trust: &Trust) -> f64 {
    let mut credit = 0.0;
    credit += match trust.account_age.unwrap_or(0) {
        age if age > 365 * DAY => 0.15,
        age if age > 90 * DAY => 0.08,
        _ => 0.0,
    };
    credit += match trust.member_for.unwrap_or(0) {
        since if since > 180 * DAY => 0.2,
        since if since > 30 * DAY => 0.12,
        since if since > 7 * DAY => 0.05,
        _ => 0.0,
    };
    credit += match trust.message_count {
        2001.. => 0.15,
        501..=2000 => 0.1,
        101..=500 => 0.05,
        _ => 0.0,
    };
    if trust.has_role {
        credit += 0.05;
    }
    if trust.has_trusted_role {
        credit += 0.05;
    }
    (1.0 - f64::min(0.6, credit)).max(0.4)
}
