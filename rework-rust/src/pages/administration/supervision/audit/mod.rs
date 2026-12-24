//! `/admin/audit`: who did what from the console, when and to what, as
//! `admin/Audit.svelte`. The journal is searched and filtered by the server;
//! `audit.js` opens a line, joins the lines added and writes the export.
mod bot_answers;
mod page_content;
mod wording;

use runique::prelude::*;

use crate::layout::{console::Console, visit::Visit};
use bot_answers::{Actions, Journal};
use kotbo_administration::supervision::audit_log;
use page_content::{AuditPage, days, figures, groups};
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_long_answer, read_long_answer_or_say},
    figures::measures::PageTab,
    page::page_links::query_of,
    writing::translated_texts::{text, texts},
};

const TEMPLATE: &str = "pages/administration/audit.html";

const PATH: &str = "/admin/audit";

const PAGE: &str = "60";

const FAILED: &str = "FAILED";

const NOTHING: &str = "-";

/// How far back the journal is read, in hours; `0` for all of it.
const WINDOWS: [(&str, &str); 4] = [
    ("24", "cns_aud_window_day"),
    ("168", "cns_aud_window_week"),
    ("720", "cns_aud_window_month"),
    ("0", "cns_aud_window_all"),
];

const USUAL_WINDOW: &str = "168";

const OUTCOMES: [(&str, &str); 3] = [
    ("", "cns_filter_all"),
    ("OK", "cns_aud_ok"),
    (FAILED, "cns_aud_failures"),
];

const TEXTS: &[&str] = &[
    "aaud_exported",
    "cns_aud_all_actions",
    "cns_aud_by",
    "cns_aud_csv",
    "cns_aud_export",
    "cns_aud_failed",
    "cns_aud_figures",
    "cns_aud_metadata",
    "cns_aud_more",
    "cns_aud_none",
    "cns_aud_none_about",
    "cns_aud_outcome",
    "cns_aud_search",
    "cns_aud_type",
    "cns_aud_window",
    "cns_refresh",
    "cns_search_clear",
    "common_close",
    "common_reason_select_one",
    "d7_loading_error",
];

#[derive(Deserialize)]
pub struct Asked {
    search: Option<String>,
    action: Option<String>,
    outcome: Option<String>,
    hours: Option<String>,
    /// The last line of the page before.
    cursor: Option<String>,
}

/// The same once checked.
#[derive(Clone, Copy)]
struct Picked<'a> {
    search: &'a str,
    action: &'a str,
    outcome: &'static str,
    hours: &'static str,
}

pub async fn audit(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let picked = Picked::of(&asked);
    let cursor = asked.cursor.as_deref().unwrap_or_default();
    let journal = async {
        let query = query_in(&picked.journal(cursor))?;
        audit_log::read(visit.engine(), visit.admin(), query).await
    };
    // Without them, the filter isn't shown.
    let actions = audit_log::read_actions(visit.engine(), visit.admin());
    let (journal, actions) = tokio::join!(
        read_long_answer_or_say::<Journal>(journal),
        read_long_answer::<Actions>(actions),
    );
    let (journal, failure) = match journal {
        Ok(journal) => (journal, None),
        Err(why) => (Journal::default(), Some(why)),
    };
    let actions = actions.unwrap_or_default().actions;
    let console = Console::of(&visit.session, PATH).described(text("cns_aud_desc"));
    let page = AuditPage {
        failure,
        search: picked.search.to_string(),
        figures: figures(&journal.entries, actions.len()),
        windows: WINDOWS
            .into_iter()
            .map(|(hours, name)| pick(name, Picked { hours, ..picked }, hours == picked.hours))
            .collect(),
        outcomes: OUTCOMES
            .into_iter()
            .map(|(outcome, name)| {
                let is_picked = outcome == picked.outcome;
                pick(name, Picked { outcome, ..picked }, is_picked)
            })
            .collect(),
        groups: groups(actions, picked.action),
        more: journal.next_cursor.map(|cursor| picked.address(&cursor)),
        days: days(journal.entries),
        text: texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "audit", &page).await
}

impl<'a> Picked<'a> {
    fn of(asked: &'a Asked) -> Self {
        let among = |values: &[(&'static str, &str)], wanted: &Option<String>| {
            values
                .iter()
                .map(|(value, _)| *value)
                .find(|value| Some(*value) == wanted.as_deref())
        };
        Self {
            search: asked.search.as_deref().unwrap_or_default().trim(),
            action: asked.action.as_deref().unwrap_or_default(),
            outcome: among(&OUTCOMES, &asked.outcome).unwrap_or_default(),
            hours: among(&WINDOWS, &asked.hours).unwrap_or(USUAL_WINDOW),
        }
    }

    /// This page, from the line `cursor` on if it isn't empty.
    fn address(&self, cursor: &str) -> String {
        let hours = if self.hours == USUAL_WINDOW {
            ""
        } else {
            self.hours
        };
        let query = query_of(&[
            ("search", self.search),
            ("action", self.action),
            ("outcome", self.outcome),
            ("hours", hours),
            ("cursor", cursor),
        ]);
        format!("{PATH}{query}")
    }

    /// The same as our route reads it.
    fn journal(&self, cursor: &str) -> String {
        let query = query_of(&[
            ("search", self.search),
            ("action", self.action),
            ("outcome", self.outcome),
            ("sinceHours", self.hours),
            ("limit", PAGE),
            ("cursor", cursor),
        ]);
        format!("{PATH}{query}")
    }
}

fn pick(name: &str, leads_to: Picked<'_>, active: bool) -> PageTab {
    PageTab {
        label: text(name),
        icon: "",
        href: leads_to.address(""),
        active,
    }
}
