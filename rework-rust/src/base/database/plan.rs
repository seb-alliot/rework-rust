//! The plans, which open modules.
use base_settings::SETTINGS;

pub const FREE: &str = "FREE";

/// The only plan on sale.
pub const PLAN_ON_SALE: &str = "PLUS";

/// Every plan, from the free one to the one agreed with a server.
pub const PLANS: [&str; 5] = [FREE, "PLUS", "PRO", "ULTIMATE", "CUSTOM"];

/// A plan's name for those who read it (`getPlanDefinition`).
pub fn plan_title(plan: &str) -> &'static str {
    match plan {
        "PLUS" => "Plus",
        "PRO" => "Pro",
        "ULTIMATE" => "Ultimate",
        "CUSTOM" => "Sur mesure",
        _ => "Gratuit",
    }
}

/// The plan `name` stands for, the free one for an unknown value.
pub fn plan_named(name: &str) -> &'static str {
    PLANS
        .into_iter()
        .find(|plan| name.eq_ignore_ascii_case(plan))
        .unwrap_or(FREE)
}

/// The plan whose modules and limits a server on the plan `name` has. With
/// `OPEN_ALL` the free one opens what the paid ones do.
pub fn opened_plan(name: &str) -> &'static str {
    match plan_named(name) {
        FREE if SETTINGS.open_all => PLAN_ON_SALE,
        plan => plan,
    }
}

/// Whether the server already has what a subscription opens, or can't get one, as
/// nothing is sold here: the setup then ends without asking for a payment.
pub fn is_served_by(
    plan: &str,
    subscription: Option<&str>,
    access_type: &str,
    code: Option<&str>,
) -> bool {
    !SETTINGS.sells_plans
        || plan != FREE
        || subscription.is_some()
        || access_type != "PERMANENT"
        || code.is_some()
}
