//! What a step changes to how far a server went.
use runique::prelude::*;

use super::step::{Bought, Step};
use base_writing::format::iso_date;
use entities_measures::guild_lifecycle;

/// What `step`, reached at `now`, changes to the line `known` of the server: `row`
/// has it to write. A first time is never overwritten.
pub(super) fn advance(
    known: &mut guild_lifecycle::Model,
    row: &mut guild_lifecycle::ActiveModel,
    step: Step,
    now: NaiveDateTime,
) {
    match step {
        Step::DashboardOpened => {
            known.dashboard_first_opened_at.get_or_insert(now);
            row.dashboard_first_opened_at = Set(known.dashboard_first_opened_at);
        }
        Step::SetupStarted { .. } => {
            known.onboarding_started_at.get_or_insert(now);
            row.onboarding_started_at = Set(known.onboarding_started_at);
        }
        Step::SetupAdvanced { step, .. } => {
            let mut seen = match known.onboarding_steps.take() {
                Some(serde_json::Value::Object(seen)) => seen,
                _ => serde_json::Map::new(),
            };
            seen.entry(step.clone())
                .or_insert_with(|| iso_date(&now).into());
            known.onboarding_steps = Some(seen.into());
            row.onboarding_steps = Set(known.onboarding_steps.clone());
            row.onboarding_last_step = Set(Some(step));
            known.onboarding_started_at.get_or_insert(now);
            row.onboarding_started_at = Set(known.onboarding_started_at);
        }
        Step::SetupCompleted {
            server_kind,
            tracks,
            ..
        } => {
            known.onboarding_completed_at.get_or_insert(now);
            row.onboarding_completed_at = Set(known.onboarding_completed_at);
            let seconds = known
                .onboarding_started_at
                .map(|start| (now - start).num_seconds().max(0))
                .and_then(|seconds| seconds.try_into().ok());
            known.onboarding_seconds = known.onboarding_seconds.or(seconds);
            row.onboarding_seconds = Set(known.onboarding_seconds);
            if server_kind.is_some() {
                row.server_kind = Set(server_kind);
            }
            row.tracks = Set(Some(tracks));
        }
        Step::GiftRedeemed { .. } => {
            let origin = known.activation_origin.take();
            known.activation_origin = origin
                .filter(|origin| !origin.is_empty())
                .or_else(|| Some("GIFT".to_string()));
            row.activation_origin = Set(known.activation_origin.clone());
        }
        Step::CodeActivated { .. } => {
            let origin = known.activation_origin.take();
            known.activation_origin = origin
                .filter(|origin| !origin.is_empty())
                .or_else(|| Some("CODE".to_string()));
            row.activation_origin = Set(known.activation_origin.clone());
        }
        Step::CheckoutStarted { .. } => {
            row.checkout_started_at = Set(Some(now));
            // One who comes back to pay didn't give up.
            row.checkout_abandoned_at = Set(None);
        }
        Step::CheckoutAbandoned { .. } => row.checkout_abandoned_at = Set(Some(now)),
        Step::TrialStarted { ends_at, .. } => {
            known.trial_started_at.get_or_insert(now);
            row.trial_started_at = Set(known.trial_started_at);
            if ends_at.is_some() {
                row.trial_ends_at = Set(ends_at);
            }
        }
        Step::TrialConverted(_) => {
            known.trial_converted_at.get_or_insert(now);
            row.trial_converted_at = Set(known.trial_converted_at);
        }
        Step::PlanChanged { bought, .. } => pays_for(row, bought),
        Step::Paid(payment) => {
            known.first_paid_at.get_or_insert(now);
            row.first_paid_at = Set(known.first_paid_at);
            known.lifetime_cents = known.lifetime_cents.saturating_add(payment.amount_cents);
            row.lifetime_cents = Set(known.lifetime_cents);
            row.mrr_cents = Set(payment.monthly_cents);
            pays_for(row, payment.bought);
            // A server that pays after it left is back.
            known.churned_at = None;
            row.churned_at = Set(None);
            row.churn_reason = Set(None);
        }
        Step::SubscriptionEnded { why } => {
            if known.churned_at.is_none() {
                known.churned_at = Some(now);
                row.churned_at = Set(Some(now));
                row.churn_reason = Set(Some(why.to_string()));
            }
            row.mrr_cents = Set(0);
        }
        Step::SetupBack { .. }
        | Step::TrialReserved(_)
        | Step::CancelScheduled { .. }
        | Step::CancelReverted { .. }
        | Step::PaymentFailed { .. } => {}
    }
}

fn pays_for(row: &mut guild_lifecycle::ActiveModel, Bought { plan, interval }: Bought) {
    row.plan = Set(plan.to_string());
    if interval.is_some() {
        row.interval = Set(interval.map(str::to_string));
    }
}
