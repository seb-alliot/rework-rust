//! The window a case is opened from: the button of the page, the file of
//! someone the cell follows, or a distress signal.
use runique::chrono_tz::Tz;
use runique::prelude::*;
use std::borrow::Cow;

use super::{
    case_content::{Shortcut, review_shortcuts},
    labels,
};
use crate::saved::{Customization, Named, TeamMember};
use tools::writing::translated_texts::text_with;

/// As `wb_new_case` of `components/wellbeing/new_case.html` takes it.
#[derive(Serialize)]
pub struct NewCase<'a> {
    /// A case about oneself would be hidden from its author: it is refused.
    viewer: &'a str,
    categories: Vec<Offered<'a>>,
    severities: Vec<Severity>,
    tags: &'a [Named],
    /// Who the case may be given to.
    team: &'a [TeamMember],
    shortcuts: Vec<Shortcut>,
}

#[derive(Serialize)]
struct Offered<'a> {
    id: &'a str,
    label: Cow<'a, str>,
    /// What the summary starts from, to fill in before the case is created.
    outline: Cow<'a, str>,
    /// Says which plan of tasks the category adds to the case.
    plan: Option<String>,
}

#[derive(Serialize)]
struct Severity {
    id: &'static str,
    label: String,
    tone: &'static str,
}

impl<'a> NewCase<'a> {
    pub fn of(
        custom: &'a Customization,
        team: &'a [TeamMember],
        viewer: &'a str,
        zone: &Tz,
    ) -> Self {
        let plan_of = |id: &str| custom.task_plans.iter().find(|plan| plan.id == id);
        Self {
            viewer,
            categories: labels::offered_categories(custom)
                .into_iter()
                .map(|category| Offered {
                    plan: category
                        .plan_id
                        .and_then(plan_of)
                        .map(|plan| text_with("wb_new_plan_hint", &[("name", &plan.label)])),
                    id: category.id,
                    label: category.label,
                    outline: category.template,
                })
                .collect(),
            severities: labels::SEVERITIES
                .into_iter()
                .map(|id| Severity {
                    id,
                    label: labels::severity(id),
                    tone: labels::severity_tone(id),
                })
                .collect(),
            tags: &custom.tags,
            team,
            shortcuts: review_shortcuts(zone),
        }
    }
}
