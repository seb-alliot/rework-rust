//! What a newcomer is told and given: `/dashboard/{guild_id}/announcement`.
mod appearance;
mod menu_pages;
mod messages;
mod thread_settings;
mod thread_steps;
mod welcome_thread;

pub use menu_pages::{GroupProblem, Groups, SentPage};
pub use messages::{ArrivalMessage, AutoRolesSettings, BoostMessage, DepartureMessage};
pub use welcome_thread::{SentThread, WelcomeThread};

use runique::{prelude::*, translation::t};

/// A number no row named `name` has: `query` holds theirs.
pub fn free_row(query: &str, name: &str) -> usize {
    let taken = query.split('&').filter_map(|sent| {
        let (sent_name, at) = sent.split_once('=')?;
        (sent_name == name).then(|| at.parse::<usize>().ok())?
    });
    taken.fold(0, |free, at| Ord::max(free, at.saturating_add(1)))
}

/// What the field `part` of the row `at` holds, without the spaces around it.
fn row_field<'a>(sent: &'a StrMap, name: &str, at: &str, part: &str) -> &'a str {
    let field = sent.get(&format!("{name}_{at}_{part}"));
    field.map(|text| text.trim()).unwrap_or_default()
}

/// The first `longest` characters of `text`.
fn cut(text: &str, longest: usize) -> String {
    text.chars().take(longest).collect()
}

/// Said of what the page can't have sent by itself.
fn not_saved() -> String {
    t("dashboard.save_failed").into_owned()
}

/// A text, as it was written: its line breaks and spaces are the member's.
fn as_written(form: &Forms, name: &str) -> String {
    let field = form.fields().get(name);
    field
        .map(|field| field.value().to_string())
        .unwrap_or_default()
}
