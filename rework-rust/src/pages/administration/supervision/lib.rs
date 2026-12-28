//! The views of the state of the bot.
pub mod ai_supervision;
pub mod audit;
mod bot_status;
pub mod configuration;
pub mod performance;
mod routes;
pub mod shards;
mod writes;

pub use routes::routes;
