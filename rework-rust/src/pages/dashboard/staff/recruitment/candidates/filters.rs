//! What the address asks of the list: its filters, its order, its search.
use std::borrow::Cow;

use crate::{
    Asked,
    saved::{Candidate, Forms},
};
use tools::page::page_links::query_of;

pub(super) const ALL: &str = "ALL";

pub(super) const PENDING: &str = "PENDING";

const OLDEST_FIRST: &str = "oldest";

pub const FORMS_TAB: &str = "google-forms";

/// A status, its name and the tone of its badge.
pub(super) const STATUSES: [(&str, &str, &str); 5] = [
    (PENDING, "recruit_status_pending", "warning"),
    ("ORAL", "recruit_status_oral", "primary"),
    ("APPROVED", "recruit_status_approved", "success"),
    ("REJECTED", "recruit_status_rejected", "danger"),
    ("AUTO_REJECTED", "recruit_status_auto_rejected", "neutral"),
];

/// What the address asks for.
pub struct View {
    pub shows_forms: bool,
    pub(super) status: String,
    pub(super) search: String,
    pub(super) form: String,
    pub(super) oldest_first: bool,
    pub(super) id: String,
    /// The candidature to open when `id` left the list.
    pub(super) then: String,
}

impl View {
    pub fn of(asked: Asked) -> Self {
        let status = asked.status.unwrap_or_default();
        let is_known = status == ALL || STATUSES.iter().any(|(known, ..)| *known == status);
        Self {
            shows_forms: asked.tab.as_deref() == Some(FORMS_TAB),
            status: if is_known {
                status
            } else {
                PENDING.to_string()
            },
            search: asked.q.unwrap_or_default(),
            form: asked.form.unwrap_or_default(),
            oldest_first: asked.sort.as_deref() == Some(OLDEST_FIRST),
            id: asked.id.unwrap_or_default(),
            then: asked.then.unwrap_or_default(),
        }
    }

    /// The filters as the address writes them, `status` and the open
    /// candidature aside.
    fn filters(&self) -> [(&str, &str); 3] {
        let sort = if self.oldest_first { OLDEST_FIRST } else { "" };
        [
            ("q", self.search.as_str()),
            ("form", self.form.as_str()),
            ("sort", sort),
        ]
    }

    /// The list under `status`, with `id` open, then `then`.
    pub(super) fn address(&self, here: &str, status: &str, id: &str, then: &str) -> String {
        // The usual status isn't written.
        let status = if status == PENDING { "" } else { status };
        let [search, form, sort] = self.filters();
        let query = query_of(&[
            ("status", status),
            search,
            form,
            sort,
            ("id", id),
            ("then", then),
        ]);
        // An address without a query would be the one of the page it is read in.
        if query.is_empty() {
            here.to_string()
        } else {
            format!("{here}{query}")
        }
    }

    /// The file of the list, in `kind`.
    pub(super) fn export(&self, here: &str, kind: &str) -> String {
        let status = if self.status == PENDING {
            ""
        } else {
            self.status.as_str()
        };
        let [search, form, sort] = self.filters();
        let query = query_of(&[("status", status), search, form, sort]);
        format!("{here}/candidatures.{kind}{query}")
    }

    /// The candidatures the filters keep, in the order asked.
    pub fn kept<'a>(&self, all: &'a [Candidate], forms: &Forms) -> Vec<&'a Candidate> {
        let search = self.search.trim().to_lowercase();
        let keeps = |candidate: &&Candidate| {
            let read = &candidate.read;
            if self.status != ALL && read.status != self.status {
                return false;
            }
            if !self.form.is_empty() && read.form() != self.form {
                return false;
            }
            if search.is_empty() {
                return true;
            }
            let about = [&read.username, &read.discord_id, &read.email, &read.notes];
            let mut words: Vec<Cow<str>> = about
                .into_iter()
                .map(|part| part.as_deref().unwrap_or_default().into())
                .collect();
            words.extend(read.answers(forms).into_iter().map(|(_, answer)| answer));
            words.join(" ").to_lowercase().contains(&search)
        };
        let mut kept: Vec<&Candidate> = all.iter().filter(keeps).collect();
        // The bot gives the latest first.
        if self.oldest_first {
            kept.reverse();
        }
        kept
    }
}
