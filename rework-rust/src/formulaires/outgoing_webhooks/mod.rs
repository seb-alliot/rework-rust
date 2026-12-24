//! The webhooks a server sends to: `/dashboard/{guild_id}/webhooks`.
mod webhook_details;
mod webhook_switch;

pub use webhook_details::WebhookDetails;
pub use webhook_switch::WebhookSwitch;
