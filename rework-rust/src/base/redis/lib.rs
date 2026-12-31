//! The Redis shared with the bot: the connection, and what is kept there to spare the
//! database or Discord. What this server keeps in its own memory is in `base_memory`.
pub mod asked_of_bot;
pub mod connection;
pub mod discord_people;
pub mod from_discord;
pub mod member_directory;
pub mod native_rules;
pub mod rank_cards;
pub mod role_echoes;
pub mod role_sizes;
pub mod scheduled_events;
pub mod server_language;
pub mod shared_with_bot;
pub mod unknown_accounts;
