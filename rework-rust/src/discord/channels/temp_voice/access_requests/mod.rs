//! Asking to enter a channel that is locked or reserved: the one outside asks from the
//! panel, its owner answers from a message sent to them. The requests and the silence after
//! a refusal are in the database: a restart loses none.
mod answering;
mod asking;
mod card;
mod delivery;
mod told_back;

pub use self::{
    answering::{Answer, answer},
    asking::ask,
};
