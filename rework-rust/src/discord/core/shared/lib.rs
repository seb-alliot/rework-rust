//! What the modules of the bot share: how each declares what it does, who asked, in
//! which language to answer, what may refuse, and what is counted.
pub mod checks;
pub mod language;
pub mod messages;
pub mod module;
pub mod screens;
pub mod sending;
pub mod server;
pub mod voices;
pub mod written_time;

pub use base_locks::turns;
