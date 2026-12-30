//! The XP of a member, and what climbing a level brings: roles, coins, points
//! for their clan and a message.
pub mod climbing;
pub mod curve;
mod daily_cap;
mod level_message;
pub mod reward_roles;
pub mod settings;
pub mod xp;

pub use curve::Curve;
pub use settings::LevelSettings;
