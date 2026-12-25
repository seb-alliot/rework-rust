//! The views of the moderation.
pub mod banned_words;
pub mod community_sites;
pub mod gdpr_export;
pub mod linked_accounts;
pub mod message_search;
mod routes;
pub mod security;
pub mod user_search;

pub use routes::routes;
