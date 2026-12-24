//! The window a case is opened from: the button of the page, the file of
//! someone the cell follows, or a distress signal.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    case_content::{Shortcut, review_shortcuts},
    case_list::Tag,
    labels,
};
use crate::saved::{Customization, TeamMember};
use pages_core::dashboard::shared::writing::translated_texts::text_with;

/// As `wb_new_case` of `components/wellbeing/new_case.html` takes it.
#[derive(Serialize)]
pub struct NewCase {
    /// A case about oneself would be hidden from its author: the bot refuses it.
    viewer: String,
    categories: Vec<Offered>,
    severities: Vec<Severity>,
    tags: Vec<Tag>,
    /// Who the case may be given to.
    team: Vec<Colleague>,
    shortcuts: Vec<Shortcut>,
}

#[derive(Serialize)]
struct Offered {
    id: String,
    label: String,
    /// What the summary starts from, to fill in before the case is created.
    outline: String,
    /// Says which plan of tasks the category adds to the case.
    plan: Option<String>,
}

#[derive(Serialize)]
struct Severity {
    id: &'static str,
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Colleague {
    id: String,
    name: String,
}

impl NewCase {
    pub fn of(custom: &Customization, team: &[TeamMember], viewer: &str, zone: &Tz) -> Self {
        let usual;
        let categories = if custom.categories.is_empty() {
            usual = labels::usual_categories();
            &usual[..]
        } else {
            &custom.categories[..]
        };
        Self {
            viewer: viewer.to_string(),
            categories: categories
                .iter()
                .map(|category| Offered {
                    id: category.id.clone(),
                    label: category.label.clone(),
                    outline: category.template.clone(),
                    plan: category
                        .plan_id
                        .as_ref()
                        .and_then(|id| custom.task_plans.iter().find(|plan| &plan.id == id))
                        .map(|plan| text_with("wb_new_plan_hint", &[("name", &plan.label)])),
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
            tags: custom
                .tags
                .iter()
                .map(|tag| Tag {
                    id: tag.id.clone(),
                    label: tag.label.clone(),
                })
                .collect(),
            team: team
                .iter()
                .map(|member| Colleague {
                    id: member.id.clone(),
                    name: member.name.clone(),
                })
                .collect(),
            shortcuts: review_shortcuts(zone),
        }
    }
}
