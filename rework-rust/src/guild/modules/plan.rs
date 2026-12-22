//! The plans, which open modules.
use crate::entities::guild;

pub const FREE: &str = "FREE";

/// The only plan on sale.
pub const PLAN_ON_SALE: &str = "PLUS";

/// The plan `name` stands for, the free one for an unknown value.
pub fn plan_named(name: &str) -> &'static str {
    ["PLUS", "PRO", "ULTIMATE", "CUSTOM"]
        .into_iter()
        .find(|plan| name.eq_ignore_ascii_case(plan))
        .unwrap_or(FREE)
}

/// The server's plan.
pub fn plan_of(guild: &guild::Model) -> &'static str {
    plan_named(&guild.plan)
}

/// Whether the server already has what a subscription opens, or can't get one:
/// the setup then ends without asking for a payment.
pub fn is_served(guild: &guild::Model) -> bool {
    guild.plan != FREE
        || guild.stripe_subscription_id.is_some()
        || guild.access_type != "PERMANENT"
        || guild.activation_code.is_some()
}
