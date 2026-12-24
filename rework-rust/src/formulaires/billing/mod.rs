//! The plan of a server: `/dashboard/{guild_id}/billing`. Written by hand: Stripe,
//! which the bot talks to, keeps the subscriptions.
mod plan_checkout;
mod subscription_transfer;

pub use plan_checkout::PlanCheckout;
pub use subscription_transfer::SubscriptionTransfer;
