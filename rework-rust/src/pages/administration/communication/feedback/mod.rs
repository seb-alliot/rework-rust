//! `/admin/feedback`: what the members reported from the dashboard, as
//! `admin/Feedback.svelte`. `?open=` shows one beside the list, with its
//! conversation; its author is told of every status and answer.
mod bot_answers;
mod page_content;
mod writes;

use runique::prelude::*;

use administration_frame::{console::Console, visit::Visit};
use bot_answers::{Opened, Reports};
use guild_core::user::feedback as reports;
use page_content::{BulkStatus, FeedbackPage, Line, Panel};
use tools::{
    answers::route_answers::{path_with, query_in, read_long_answer_or_say},
    figures::measures::PageTab,
    page::page_links::query_of,
    writing::{kept_texts::kept_texts, translated_texts::text},
};

pub use writes::{reply, set_status, set_statuses};

const TEMPLATE: &str = "pages/administration/feedback.html";

const PATH: &str = "/admin/feedback";

/// How far a report went: its text and its tone.
const STATUSES: [(&str, &str, &str); 5] = [
    ("NEW", "cns_fb_status_new", "info"),
    ("ACKNOWLEDGED", "cns_fb_status_acknowledged", "primary"),
    ("PLANNED", "cns_fb_status_planned", "warning"),
    ("DONE", "cns_fb_status_done", "success"),
    ("DECLINED", "cns_fb_status_declined", "neutral"),
];

const TYPES: [(&str, &str); 4] = [
    ("retour", "cns_fb_type_opinion"),
    ("bloquage", "cns_fb_type_bug"),
    ("suggestion", "cns_fb_type_suggestion"),
    ("autre", "cns_fb_type_other"),
];

const TEXTS: &[&str] = &[
    "cns_fb_bulk_statuses",
    "cns_fb_none",
    "cns_fb_none_about",
    "cns_fb_reply",
    "cns_fb_reply_hint",
    "cns_fb_reply_label",
    "cns_fb_reply_none",
    "cns_fb_reply_ph",
    "cns_fb_status",
    "cns_fb_status_label",
    "cns_fb_type",
    "cns_refresh",
    "common_close",
    "d1_fb_download_failed",
    "ppan_apply",
    "sev_select_all",
    "sev_selected_one",
    "sev_selected_other",
];

#[derive(Default, Deserialize)]
pub struct Asked {
    status: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    /// The report shown beside the list.
    open: Option<String>,
}

/// What of the list is shown: empty for everything.
#[derive(Clone, Copy)]
struct Picked {
    status: &'static str,
    kind: &'static str,
}

pub async fn feedback(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let picked = Picked::of(&asked);
    let list = async {
        let query = query_in(&picked.address("", ""))?;
        reports::read_all(visit.engine(), visit.signed_in(), query).await
    };
    let open = asked.open.filter(|id| !id.is_empty());
    let (list, open) = tokio::join!(read_long_answer_or_say::<Reports>(list), async {
        let id = open?;
        let report = async {
            reports::read_one(visit.engine(), visit.signed_in(), path_with("id", &id)?).await
        };
        Some(read_long_answer_or_say::<Opened>(report).await)
    });
    let mut failures = Vec::new();
    let has_list = list.is_ok();
    let lines = match list {
        Ok(list) => list.feedbacks,
        Err(why) => {
            failures.push(why);
            Vec::new()
        }
    };
    let panel = match open {
        Some(Ok(opened)) => Some(Panel::of(opened.feedback)),
        Some(Err(why)) => {
            failures.push(why);
            None
        }
        None => None,
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_fb_desc"));
    let page = FeedbackPage {
        failures,
        has_list,
        statuses: picked.statuses(),
        types: picked.types(),
        lines: lines
            .into_iter()
            .map(|report| Line::of(report, picked))
            .collect(),
        bulk_statuses: BulkStatus::all(),
        panel,
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "feedback", &page).await
}

impl Picked {
    fn of(asked: &Asked) -> Self {
        let status = asked.status.as_deref();
        let kind = asked.kind.as_deref();
        Self {
            status: STATUSES
                .into_iter()
                .map(|(value, ..)| value)
                .find(|value| Some(*value) == status)
                .unwrap_or_default(),
            kind: TYPES
                .into_iter()
                .map(|(value, _)| value)
                .find(|value| Some(*value) == kind)
                .unwrap_or_default(),
        }
    }

    /// This list, with something more in its address if `value` isn't empty.
    fn address(self, name: &str, value: &str) -> String {
        let query = query_of(&[("status", self.status), ("type", self.kind), (name, value)]);
        format!("{PATH}{query}")
    }

    fn statuses(self) -> Vec<PageTab> {
        [("", "cns_filter_all")]
            .into_iter()
            .chain(STATUSES.into_iter().map(|(value, name, _)| (value, name)))
            .map(|(status, name)| pick(name, Self { status, ..self }, status == self.status))
            .collect()
    }

    fn types(self) -> Vec<PageTab> {
        [("", "cns_filter_all")]
            .into_iter()
            .chain(TYPES)
            .map(|(kind, name)| pick(name, Self { kind, ..self }, kind == self.kind))
            .collect()
    }
}

fn pick(name: &str, leads_to: Picked, active: bool) -> PageTab {
    PageTab {
        label: text(name),
        icon: "",
        href: leads_to.address("", ""),
        active,
    }
}
