//! Starts a part of the game over: `/economy/reset`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/reset` (`guild::economy::reset::reset_game`).
//! It empties several tables and writes no column: no model has its field. Only the browser
//! checks the word typed, as on the page of the bot.
use runique::prelude::serde_json::Value;

use crate::formulaires::bad_request;
use base::common::web::response::Failure;
use form_shared::page_form::{Sent::Words, page_form};

/// The parts that go back on their own, as the journal names them.
const PARTS: [(&str, &str); 7] = [
    ("all", "Global (tout réinitialiser)"),
    ("profiles", "Profils des joueurs"),
    ("items", "Objets de la boutique"),
    ("config", "Configuration"),
    ("guilds", "Guildes RPG"),
    ("titles", "Titres RPG"),
    ("bestiary", "Bestiaire du serveur"),
];
page_form!(
    /// The part to start over.
    Reset,
    "fresh_start",
    &[("component", Words)],
);

impl Reset {
    /// The part sent, and how the journal names it.
    pub fn read(sent: &Value) -> Result<(&'static str, &'static str), Failure> {
        let part = sent.get("component").and_then(Value::as_str);
        let part = part
            .filter(|part| !part.is_empty())
            .ok_or_else(|| bad_request("api.game_reset_missing"))?;
        let known = PARTS.into_iter().find(|(known, _)| *known == part);
        known.ok_or_else(|| bad_request("api.game_reset_unknown"))
    }
}
