//! What the cell is reminded of every hour. Nothing here says what a case holds.
// Bot: wellbeingReminders.ts.
mod access_review;
mod cases;
pub mod dissolution;
mod erasures;
mod weekly_digest;

use discord_shared::checks::failures::Failed;
use runique::prelude::*;

use crate::presence;

/// One that fails doesn't keep the others.
pub async fn send_due(engine: &AEngine) -> Result<(), Failed> {
    let done = [
        ("échéances", cases::remind_due(engine).await),
        ("dossiers inactifs", cases::remind_stale(engine).await),
        ("prises de nouvelles", cases::ask_for_news(engine).await),
        ("dossiers à effacer", erasures::announce_cases(engine).await),
        // Before the notes: someone found gone shortens theirs.
        ("personnes suivies", presence::check_everyone(engine).await),
        ("notes à effacer", erasures::announce_notes(engine).await),
        ("revue des accès", access_review::ask(engine).await),
        ("résumé de la semaine", weekly_digest::send(engine).await),
        ("fermetures", dissolution::apply_due(engine).await),
    ];
    for (what, done) in done {
        if let Err(failure) = done {
            tracing::error!(%failure, what, "relances de la cellule en échec");
        }
    }
    Ok(())
}
