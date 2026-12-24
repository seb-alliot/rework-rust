//! What the page says once the member comes back from paying.
use runique::prelude::*;

use super::FREE;
use crate::{saved::Status, wording::rank};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

/// Said on the way back from a payment that went through.
#[derive(Serialize)]
pub(super) struct Thanks {
    pub(super) title: String,
    pub(super) body: String,
}

/// The server outgrew the sizes of its plan: the plan made for it is offered
/// instead of blocking anything.
#[derive(Serialize)]
pub(super) struct Grown {
    body: String,
    button: String,
}

/// What the plan just paid for brings, and the one thing to do next.
pub(super) fn thanks(status: &Status, plan: &str) -> Thanks {
    let paid = status
        .plans
        .iter()
        .find(|card| card.key == plan && card.key != FREE);
    let soon = text("bill_thanks_modules");
    match paid {
        Some(paid) => Thanks {
            title: text_with("bill_thanks_plan", &[("plan", &paid.name)]),
            body: format!("{} {soon}", paid.description),
        },
        None => Thanks {
            title: text("bill_thanks"),
            body: soon,
        },
    }
}

/// `None` unless a living subscription is on a plan smaller than the one made
/// for the size of the server.
pub(super) fn grown(status: &Status, plan: &str) -> Option<Grown> {
    let eligible = status.eligible_plan.as_deref()?;
    if !status.has_live_subscription || rank(eligible) <= rank(plan) {
        return None;
    }
    let current = status.plans.iter().find(|card| card.key == plan)?;
    let next = status.plans.iter().find(|card| card.key == eligible)?;
    current.member_range.as_ref()?;
    let outgrown = match status.member_count {
        Some(members) => text_with(
            "bill_grown_members",
            &[("members", &number(members)), ("plan", &current.name)],
        ),
        None => text_with("bill_grown_no_count", &[("plan", &current.name)]),
    };
    let made_for = text_with(
        "bill_grown_next",
        &[("plan", &next.name), ("description", &next.description)],
    );
    Some(Grown {
        body: format!("{outgrown} {made_for}"),
        button: text_with("bill_switch_to_plan", &[("plan", &next.name)]),
    })
}
