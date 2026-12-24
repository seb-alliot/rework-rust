//! What every theme uses and that needs none of them. The app names these
//! modules `crate::common`, `crate::discord`…
pub mod auth;
pub mod bot;
pub mod cache;
pub mod common;
pub mod discord;
pub mod settings;

// So that `crate::entities` is written here as everywhere else.
use ::entities;
