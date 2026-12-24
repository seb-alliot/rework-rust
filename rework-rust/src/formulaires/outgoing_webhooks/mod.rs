//! The webhooks a server sends to: `/dashboard/{guild_id}/webhooks`. The
//! handler judges `events` and `url` (`guild::outgoing_webhooks`), and gives
//! them with `add_value`.
mod new_webhook;
mod webhook_changes;

pub use new_webhook::NewWebhook;
pub use webhook_changes::WebhookChanges;
