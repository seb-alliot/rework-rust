//! The score of a whole text, remembered: a raid pastes the same one hundreds of times.
// Bot: aegisProcessor.ts, `scanText`.
mod remembered;
pub mod topics;

use std::sync::{LazyLock, Mutex, PoisonError};

use runique::prelude::Duration;

use self::remembered::Remembered;
use super::{
    api::{self, Models, Notes, Unscored},
    text::{fingerprint, parts},
};

const FRESH_FOR: Duration = Duration::from_secs(600);
const MOST_KEPT: usize = 5000;

static SCORED: LazyLock<Mutex<Remembered<Notes>>> =
    LazyLock::new(|| Mutex::new(Remembered::new(MOST_KEPT, Some(FRESH_FOR))));

/// The worst toxicity of its parts, and the emotion of the first one. Nothing more is asked
/// once a part reaches `enough`, in points out of a hundred.
pub async fn score(
    text: &str,
    saves: bool,
    enough: i32,
    models: Models,
) -> Result<Notes, Unscored> {
    let Models { toxicity, emotion } = models;
    if !toxicity && !emotion {
        return Ok(Notes::default());
    }
    // A text scored without being shared must not pass for shared.
    let name = format!("{saves}:{toxicity}:{emotion}:{}", fingerprint(text));
    let known = {
        let scored = SCORED.lock().unwrap_or_else(PoisonError::into_inner);
        scored.recall(&name)
    };
    if let Some(known) = known {
        return Ok(known);
    }
    let mut worst: Option<Notes> = None;
    for part in parts(text) {
        let found = api::score(part, saves, models).await?;
        let notes = worst.get_or_insert(found);
        if found.toxicity > notes.toxicity {
            notes.toxicity = found.toxicity;
        }
        let is_enough = notes
            .toxicity
            .is_some_and(|toxicity| toxicity * 100.0 >= f64::from(enough));
        if !toxicity || is_enough {
            break;
        }
    }
    let notes = worst.unwrap_or_default();
    let mut scored = SCORED.lock().unwrap_or_else(PoisonError::into_inner);
    scored.keep(name, notes);
    Ok(notes)
}
