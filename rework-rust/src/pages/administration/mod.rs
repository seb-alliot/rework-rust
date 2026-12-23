//! `/admin`: the console of Kotbo's own administrators, over every server. It
//! isn't in a server's dashboard: its frame is `layouts/administration.html`,
//! filled by `console.rs`. An address without a page is `not_found.rs`'s.
pub mod achievements;
pub mod activation;
pub mod activity;
pub mod ai_supervision;
pub mod analytics;
pub mod audit;
pub mod banned_words;
pub mod billing;
pub mod broadcast;
pub mod community_sites;
pub mod configuration;
mod console;
pub mod feature_pages;
pub mod feedback;
mod figures;
pub mod gdpr_export;
pub mod instances;
pub mod linked_accounts;
pub mod message_search;
mod no_access;
pub mod not_found;
pub mod overview;
pub mod performance;
mod searched_list;
pub mod security;
pub mod server_sheet;
pub mod servers;
pub mod shards;
pub mod support_server;
pub mod user_search;
mod visit;
pub mod whitelabel;
pub mod wrapped;
