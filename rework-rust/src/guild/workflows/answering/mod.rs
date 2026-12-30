//! What an automatic answer does once it is triggered, whatever triggered it: whether a
//! text matches it, what it answers and where, the roles it gives and takes.
// Bot: autoResponseService.ts.
pub mod cooldowns;
pub mod delivery;
mod pattern_translation;
mod patterns;
pub mod response;
pub mod roles;
pub mod rules;
