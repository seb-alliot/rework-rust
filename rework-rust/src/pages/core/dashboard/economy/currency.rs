//! The money of a server.
use runique::prelude::*;

use crate::dashboard::shared::discord::discord_text::{Piece, pieces};

/// As `components/economy/currency.html` takes it.
#[derive(Serialize)]
pub struct Currency {
    pub name: String,
    /// Its image goes first.
    pub has_icon: bool,
    emoji: Vec<Piece>,
}

impl Currency {
    pub fn of(name: &str, emoji: &str, has_icon: bool) -> Self {
        Self {
            name: name.to_owned(),
            has_icon,
            emoji: pieces(emoji),
        }
    }
}
