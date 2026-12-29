//! `/api/dashboard/guilds/{guild_id}/billing` and `/api/dashboard/billing`: the plan of a
//! server, what threatens its payment, and the customer portal of Stripe.
//!
//! What takes or moves money stays with the bot: its webhook, the pages where a plan or
//! a gift is paid, the gift codes and the transfer of a subscription.
pub mod alert;
mod billing_member;
mod gifts;
mod offers;
pub mod overview;
pub mod portal;
mod referral;
mod routes;
mod staff_access;
pub mod status;
mod stripe;
mod trial;

pub use routes::routes;

/// Whether Stripe may still charge a subscription with that `status`: only a closed one
/// is over for good.
fn is_alive(status: Option<&str>) -> bool {
    const ALIVE: [&str; 6] = [
        "active",
        "trialing",
        "past_due",
        "unpaid",
        "incomplete",
        "paused",
    ];

    status.is_some_and(|status| ALIVE.contains(&status))
}
