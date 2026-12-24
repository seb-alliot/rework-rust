//! The plans on sale, each with the one thing the member can do about it.
use runique::prelude::*;

use super::{
    saved::{PlanCard, Status},
    wording::{price, rank},
};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

const MONTHS_PER_YEAR: f64 = 12.0;

/// A card of the grid.
#[derive(Serialize)]
pub struct Offer {
    key: String,
    name: String,
    tagline: String,
    description: String,
    is_current: bool,
    is_free: bool,
    /// Both prices are written: the page shows the one of the interval picked.
    month: Option<String>,
    year: Option<String>,
    /// The trial note is said under its price once a referral code is typed.
    is_purchasable: bool,
    /// The sizes of server it is made for.
    members: String,
    /// `current`, `contact`, `portal`, `buy` or `none`.
    action: &'static str,
    label: String,
    /// The label of `buy` once a referral code is typed.
    with_code: String,
}

/// The cards, from the smallest plan to the largest.
pub fn offers(status: &Status, current: &str) -> Vec<Offer> {
    let trial_days = status.trial.as_ref().map_or(0, |trial| trial.days);
    let mut plans: Vec<&PlanCard> = status.plans.iter().collect();
    plans.sort_by_key(|plan| rank(&plan.key));
    plans
        .into_iter()
        .map(|plan| {
            let is_current = plan.key == current;
            let is_above = rank(&plan.key) > rank(current);
            let name = plan.name.as_str();
            let mut with_code = String::new();
            let (action, label) = if is_current {
                ("current", text("bill_your_plan"))
            } else if plan.key == "CUSTOM" {
                ("contact", text("bill_contact"))
            } else if status.has_live_subscription {
                // Changing plan during a subscription, up or down, is done at
                // Stripe's portal, which works out the prorata by itself. A
                // closed subscription leaves room for paying a new one.
                ("portal", text("bill_change_plan"))
            } else if plan.purchasable && is_above {
                with_code = text_with(
                    "bill_try_plan",
                    &[("plan", name), ("days", &number(trial_days))],
                );
                ("buy", text_with("bill_switch_to", &[("plan", name)]))
            } else {
                // Nothing to do on this card, for three reasons the page tells
                // apart: a tailored agreement already has it all, a lower plan
                // isn't a purchase, and a missing Stripe price is a mistake in
                // the setup of the instance.
                let why = if current == "CUSTOM" {
                    "bill_in_agreement"
                } else if !is_above {
                    "bill_lower_plan"
                } else {
                    "bill_coming_soon"
                };
                ("none", text(why))
            };
            Offer {
                key: plan.key.clone(),
                name: plan.name.clone(),
                tagline: plan.tagline.clone(),
                description: plan.description.clone(),
                is_current,
                is_free: plan.key == "FREE",
                month: plan.price_cents.map(|cents| price(cents.month)),
                year: plan.price_cents.map(|cents| price(cents.year)),
                is_purchasable: plan.purchasable,
                members: members(plan),
                action,
                label,
                with_code,
            }
        })
        .collect()
}

fn members(plan: &PlanCard) -> String {
    let Some(range) = &plan.member_range else {
        return text("bill_no_module");
    };
    let min = number(range.min);
    match range.max {
        None => text_with("bill_members_above", &[("min", &min)]),
        Some(max) if range.min == 0 => text_with("bill_members_up_to", &[("max", &number(max))]),
        Some(max) => text_with(
            "bill_members_range",
            &[("min", &min), ("max", &number(max))],
        ),
    }
}

/// What paying by the year saves, as `−17%`. The discount differs from a plan
/// to the next: the smallest is said, which is true for every server. `None`
/// when no plan saves anything.
pub fn yearly_saving(plans: &[PlanCard]) -> Option<String> {
    plans
        .iter()
        .filter_map(|plan| plan.price_cents)
        .filter(|cents| cents.month > 0.0)
        .map(|cents| ((1.0 - cents.year / (cents.month * MONTHS_PER_YEAR)) * 100.0).round() as i64)
        .min()
        .filter(|percent| *percent > 0)
        .map(|percent| format!("−{percent}%"))
}
