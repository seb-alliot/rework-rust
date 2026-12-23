//! What the cell words for itself: its categories and the outline of their
//! summary, its tags, what it does when a case turns critical, its usual plans
//! of tasks and the starts of its notes. A cell of the network that shares its
//! referents shares these too, to take as they are.
use runique::prelude::serde_json::{self, Value as Json};
use runique::prelude::*;

use super::labels;
use super::saved::{Category, CustomSource, Customization};
use crate::pages::dashboard::shared::translated_texts::{number, text_with};

/// The most of each the bot keeps.
const MOST: Most = Most {
    categories: 12,
    tags: 12,
    crisis_tasks: 10,
    task_plans: 10,
    plan_tasks: 15,
    note_templates: 10,
};

#[derive(Serialize)]
struct Most {
    categories: usize,
    tags: usize,
    crisis_tasks: usize,
    task_plans: usize,
    plan_tasks: usize,
    note_templates: usize,
}

/// As `wb_customization` of `components/wellbeing/customization.html` takes it.
#[derive(Serialize)]
pub struct OwnWords {
    /// As the bot keeps them, for the script which writes the blocks.
    saved: Json,
    /// The categories offered while the cell wrote none.
    usual_categories: [Category; 4],
    most: Most,
    sources: Vec<Source>,
}

/// A cell of the network whose words may be taken.
#[derive(Serialize)]
struct Source {
    id: String,
    name: String,
    kinds: [Kind; 5],
}

/// A block of the source: `id` as the bot names it.
#[derive(Serialize)]
struct Kind {
    id: &'static str,
    label: String,
    has_any: bool,
}

impl OwnWords {
    pub fn of(saved: &Customization, sources: Vec<CustomSource>) -> Self {
        let kind = |id, label: &str, count: i64| Kind {
            id,
            label: text_with(label, &[("count", &number(count))]),
            has_any: count > 0,
        };
        Self {
            saved: serde_json::to_value(saved).unwrap_or_default(),
            usual_categories: labels::usual_categories(),
            most: MOST,
            sources: sources
                .into_iter()
                .map(|source| Source {
                    kinds: [
                        kind(
                            "categories",
                            "wb_custom_kind_categories",
                            source.counts.categories,
                        ),
                        kind("tags", "wb_custom_kind_tags", source.counts.tags),
                        kind(
                            "crisisTasks",
                            "wb_custom_kind_crisisTasks",
                            source.counts.crisis_tasks,
                        ),
                        kind(
                            "taskPlans",
                            "wb_custom_kind_taskPlans",
                            source.counts.task_plans,
                        ),
                        kind(
                            "noteTemplates",
                            "wb_custom_kind_noteTemplates",
                            source.counts.note_templates,
                        ),
                    ],
                    id: source.guild_id,
                    name: source.guild_name,
                })
                .collect(),
        }
    }
}
