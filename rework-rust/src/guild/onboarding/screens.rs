//! The screens of the setup.
use runique::prelude::serde_json::Value;

use super::acquisition::Step;

/// The screens of the setup, in order (`ONBOARDING_STEPS` of
/// `packages/contracts`).
const STEPS: [&str; 30] = [
    "welcome",
    "kind",
    "migration-bots",
    "migration-findings",
    "tracks",
    "identity",
    "theme",
    "tickets",
    "map-access",
    "map-staff",
    "map-tickets",
    "map-welcome",
    "map-stats",
    "map-text",
    "map-fun",
    "map-voice",
    "structure",
    "moderation",
    "logs",
    "staff",
    "greeting",
    "rules",
    "levels",
    "economy",
    "economy-shop",
    "animation",
    "animation-drops",
    "mcp",
    "recap",
    "checkout",
];

/// What the new state tells of the visitor. The dashboard sends all of it each
/// time, never which screen was just left: only the difference says so.
pub fn reached(previous: Option<&Value>, next: &Value) -> Vec<Step> {
    let from = previous.and_then(screen);
    let Some(step) = screen(next).filter(|step| Some(step) != from.as_ref()) else {
        return Vec::new();
    };
    let rank = |screen: &str| STEPS.iter().position(|step| *step == screen);
    let is_back = match (from.as_deref().and_then(rank), rank(&step)) {
        (Some(from), Some(to)) => to < from,
        _ => false,
    };
    if from.is_none() {
        return vec![
            Step::SetupStarted { step: step.clone() },
            Step::SetupAdvanced { step, from },
        ];
    }
    vec![if is_back {
        Step::SetupBack { step, from }
    } else {
        Step::SetupAdvanced { step, from }
    }]
}

fn screen(state: &Value) -> Option<String> {
    let step = state.get("step")?.as_str()?.trim();
    (!step.is_empty()).then(|| step.chars().take(64).collect())
}
