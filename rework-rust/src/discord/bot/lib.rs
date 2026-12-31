//! The bot on Discord, in a process of its own (`rework-rust bot`): restarting the
//! dashboard doesn't cut it. The TypeScript bot is connected beside it, for what isn't
//! written in Rust yet: `rustOwnership.ts` lists what it leaves to this one.
mod asked;
mod connection;
mod events;
mod interactions;
mod kept_sessions;
mod modules;
mod received;
mod tasks;
mod under_way;

pub use connection::run;
