//! What a newcomer is told and given: `/dashboard/{guild_id}/announcement`.
mod menu_pages;
mod messages;
mod thread_settings;
mod thread_steps;

pub use menu_pages::MenuPages;
pub use messages::{ArrivalMessage, AutoRolesSettings, BoostMessage, DepartureMessage};
pub use thread_settings::ThreadSettings;
pub use thread_steps::ThreadSteps;

use runique::prelude::*;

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

/// A text, as it was written: its line breaks and spaces are the member's.
fn as_written(form: &Forms, name: &str) -> String {
    let field = form.fields().get(name);
    field
        .map(|field| field.value().to_string())
        .unwrap_or_default()
}
