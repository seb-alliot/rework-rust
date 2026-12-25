//! What applies to every server: the accounts, the words and the sites.
pub mod accounts;
pub mod banned_words;
pub mod community_sites;
mod routes;

pub use routes::routes;
