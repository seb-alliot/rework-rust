//! Asking Discord, and changing something there.
mod addresses;
pub mod api;
mod at_once;
pub mod attached_files;
pub mod changes;
pub mod interactions;
mod kind;
pub mod messages;
pub mod oauth;
pub mod pace;
pub mod recent;
pub mod shared_webhook;
pub mod webhooks;

pub(crate) use addresses::checked_id;
pub use at_once::a_few_at_once;
pub use kind::Kind;
