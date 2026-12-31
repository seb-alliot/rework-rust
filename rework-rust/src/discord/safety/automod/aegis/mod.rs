//! AegisAI, which scores how toxic a message is and what it feels like. Nothing is scored
//! while an event is handled: a message, a correction or a nickname goes to the queue, and
//! what comes of it is decided in [`processing`].
//!
//! Turned off, the messages still leave when the server shares them for AegisAI to learn.
// Bot: aegis.module.ts.
mod api;
mod banned_words;
pub mod buttons;
mod cards;
mod found;
pub mod from_dashboard;
pub mod messages;
pub mod nicknames;
mod past;
mod processing;
pub mod queue;
mod raised;
pub mod retention;
mod scope;
mod scoring;
mod settings;
mod signals;
mod slow_modes;
mod statistics;
mod text;
mod tickets;
mod toxic;

use runique::prelude::AEngine;

use discord_shared::checks::failures::Failed;

/// Every minute: what a restart left behind, and what AegisAI missed.
pub async fn watch(engine: &AEngine) -> Result<(), Failed> {
    queue::start(engine);
    slow_modes::lift_overdue(&engine.db).await?;
    past::history::tick(engine).await
}
