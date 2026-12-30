//! The rules of the temporary voice channels: who opens one and how it is born, who
//! enters, sees and writes, who may change it, and what is remembered of it. Nothing here
//! asks Discord anything: `discord_temp_voice` does, with what these rules answer.
pub mod acting;
pub mod generators;
mod names;
pub mod open;
pub mod own_settings;
pub mod ownership;
pub mod presentation;
pub mod renaming;
pub mod requests;
pub mod reservation;
pub mod rights;
pub mod settings;
mod texts;
pub mod writing;
