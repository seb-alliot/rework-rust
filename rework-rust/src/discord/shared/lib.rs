//! What the modules of the bot share: how each declares what it does, who asked, in
//! which language to answer, what may refuse, and what is counted.
pub mod account_picture;
pub mod afk_channel;
pub mod brief_wait;
pub mod calls;
pub mod counts;
pub mod deleted_messages;
pub mod deliver_once;
pub mod described;
pub mod embeds;
pub mod failures;
pub mod flags;
pub mod forms;
pub mod language;
pub mod latency;
pub mod member_case;
pub mod moderators;
pub mod module;
pub mod panels;
pub mod places;
pub mod progression;
pub mod reaction_emojis;
pub mod recent_memory;
pub mod refusals;
pub mod server_settings;
pub mod servers;
pub mod voice;
pub mod voice_connection;
pub mod voice_moves;
pub mod voice_silence;
pub mod written_time;

pub use base_locks::turns;
