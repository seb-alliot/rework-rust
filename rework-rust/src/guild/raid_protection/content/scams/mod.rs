//! The scams written in a message: the addresses it leads to, the words that give a fake
//! giveaway or a fake job away, and what the traps of the servers already caught.
mod addresses;
pub mod dataset;
mod detection;
mod domains;
mod feeds;
mod known;
mod lookalikes;
mod punycode;
mod scam_words;
mod signals;
pub mod trapped;

pub use detection::{Detected, Sign, found_in, found_in_picture, known_in};
pub use feeds::keep_fresh;
pub use known::{is_known_text, known_domains};
