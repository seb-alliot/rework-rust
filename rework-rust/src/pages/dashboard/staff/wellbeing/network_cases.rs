//! The cases of the other servers of the network entrusted to the member as
//! their referent there. They read and annotate them here; the cell they come
//! from keeps the rest.
use runique::prelude::*;

use super::labels;
use super::saved::{Customization, EntrustedCase};
use crate::pages::dashboard::shared::translated_texts::text_with;

/// As `wb_network_cases` of `components/wellbeing/network_cases.html` takes it.
#[derive(Serialize)]
pub struct Entrusted {
    title: String,
    /// Who the case is about, with `{name}` left for the script which opens it.
    about: String,
    cases: Vec<Case>,
}

#[derive(Serialize)]
struct Case {
    id: String,
    title: String,
    server: String,
    category: String,
    severity: String,
    severity_tone: &'static str,
    status: String,
    status_tone: &'static str,
}

impl Entrusted {
    /// `None` without a case: the page shows nothing of it. The categories are
    /// named as this cell names its own.
    pub fn of(cases: Vec<EntrustedCase>, custom: &Customization) -> Option<Self> {
        if cases.is_empty() {
            return None;
        }
        Some(Self {
            title: text_with(
                "wb_network_cases_title",
                &[("count", &cases.len().to_string())],
            ),
            about: text_with("wb_network_cases_subject", &[("name", "{name}")]),
            cases: cases
                .into_iter()
                .map(|case| Case {
                    category: labels::category(custom, &case.category),
                    severity: labels::severity(&case.severity),
                    severity_tone: labels::severity_tone(&case.severity),
                    status: labels::status(&case.status),
                    status_tone: labels::status_tone(&case.status),
                    id: case.id,
                    title: case.title,
                    server: case.guild_name,
                })
                .collect(),
        })
    }
}
