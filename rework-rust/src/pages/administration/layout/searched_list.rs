//! What is over a list of the console: a search, and what narrows it, which
//! `searched_list.js` does without asking the server (`AdminToolbar.svelte`).
use runique::prelude::Serialize;

use pages_core::dashboard::shared::writing::translated_texts::{number, text};

/// `components/admin/list_tools.html`.
#[derive(Serialize)]
pub struct ListTools {
    placeholder: String,
    clear: String,
    filters: String,
    /// The first one is picked when the page opens.
    picks: Vec<Pick>,
    /// How many are left: `{n} code`, `{n} codes`.
    one: String,
    many: String,
}

#[derive(Serialize)]
struct Pick {
    /// Among the `data-states` of a row; empty for all of them.
    state: String,
    label: String,
    count: String,
}

impl ListTools {
    /// `counted`: the names of the texts for one and for several. `picks`: a
    /// state, its text, and how many rows have it.
    pub fn of(
        placeholder: &str,
        counted: (&str, &str),
        picks: &[(&'static str, &str, usize)],
    ) -> Self {
        Self {
            placeholder: text(placeholder),
            clear: text("cns_search_clear"),
            filters: text("cns_list_filters"),
            picks: picks
                .iter()
                .map(|(state, label, count)| Pick {
                    state: (*state).to_string(),
                    label: text(label),
                    count: number(*count as i64),
                })
                .collect(),
            one: text(counted.0),
            many: text(counted.1),
        }
    }

    /// One more pick, for a name that isn't a text of ours.
    pub fn and(mut self, state: String, label: String, count: usize) -> Self {
        let count = number(count as i64);
        self.picks.push(Pick {
            state,
            label,
            count,
        });
        self
    }
}
