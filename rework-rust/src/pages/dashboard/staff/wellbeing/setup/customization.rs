//! What the cell words for itself: its categories and the outline of their
//! summary, its tags, what it does when a case turns critical, its usual plans
//! of tasks and the starts of its notes. A cell of the network that shares its
//! referents shares these too, to take as they are.
use runique::prelude::*;

use crate::{
    cases::labels::{Offered, offered_categories},
    saved::{CrisisTask, CustomSource, Customization, Named, NoteTemplate, PlanTask, TaskPlan},
};
use guild_wellbeing::formulaires::{
    MOST_CATEGORIES, MOST_CRISIS_TASKS, MOST_NOTE_TEMPLATES, MOST_PLAN_TASKS, MOST_PLANS, MOST_TAGS,
};
use tools::writing::translated_texts::{number, text_with};

/// The most of each the server keeps.
const MOST: Most = Most {
    categories: MOST_CATEGORIES,
    tags: MOST_TAGS,
    crisis_tasks: MOST_CRISIS_TASKS,
    task_plans: MOST_PLANS,
    plan_tasks: MOST_PLAN_TASKS,
    note_templates: MOST_NOTE_TEMPLATES,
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

/// A block of the page, saved on its own. Its name is the one the server reads.
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Block {
    Categories,
    Tags,
    CrisisTasks,
    TaskPlans,
    NoteTemplates,
}

impl Block {
    pub const ALL: [Self; 5] = [
        Self::Categories,
        Self::Tags,
        Self::CrisisTasks,
        Self::TaskPlans,
        Self::NoteTemplates,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Categories => "categories",
            Self::Tags => "tags",
            Self::CrisisTasks => "crisisTasks",
            Self::TaskPlans => "taskPlans",
            Self::NoteTemplates => "noteTemplates",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|block| block.name() == name)
    }
}

/// The blocks as `wb_own_block` of `components/wellbeing/customization.html`
/// takes them.
#[derive(Serialize)]
pub struct Blocks<'a> {
    blocks: &'a [Block],
    /// The usual ones while the cell wrote none.
    categories: Vec<Offered<'a>>,
    tags: &'a [Named],
    crisis_tasks: &'a [CrisisTask],
    /// The steps are the bot's.
    crisis_default: bool,
    task_plans: &'a [TaskPlan],
    note_templates: &'a [NoteTemplate],
    most: Most,
}

impl<'a> Blocks<'a> {
    /// Those of `blocks` alone are drawn.
    pub fn of(saved: &'a Customization, blocks: &'a [Block]) -> Self {
        Self {
            blocks,
            categories: offered_categories(saved),
            tags: &saved.tags,
            crisis_tasks: &saved.crisis_tasks,
            crisis_default: saved.crisis_default,
            task_plans: &saved.task_plans,
            note_templates: &saved.note_templates,
            most: MOST,
        }
    }
}

/// A line to write in a block: `at`, its number there.
#[derive(Serialize)]
pub struct Line {
    pub block: Block,
    pub at: usize,
    /// The plans a category may start a case with.
    pub plans: Vec<TaskPlan>,
    category: Offered<'static>,
    tag: Named,
    step: CrisisTask,
    plan: TaskPlan,
    note: NoteTemplate,
}

impl Line {
    pub fn blank(block: Block, at: usize, plans: Vec<TaskPlan>) -> Self {
        let none = String::new;
        Self {
            block,
            at,
            plans,
            category: Offered::default(),
            tag: Named {
                id: none(),
                label: none(),
            },
            step: CrisisTask {
                label: none(),
                due_hours: 24,
            },
            plan: TaskPlan {
                id: none(),
                label: none(),
                tasks: vec![blank_task()],
            },
            note: NoteTemplate {
                id: none(),
                label: none(),
                text: none(),
            },
        }
    }
}

pub fn blank_task() -> PlanTask {
    PlanTask {
        label: String::new(),
        due_days: None,
    }
}

/// As `wb_customization` of `components/wellbeing/customization.html` takes it.
#[derive(Serialize)]
pub struct OwnWords<'a> {
    blocks: Blocks<'a>,
    sources: Vec<Source<'a>>,
}

/// A cell of the network whose words may be taken.
#[derive(Serialize)]
struct Source<'a> {
    id: &'a str,
    name: &'a str,
    kinds: [Kind; 5],
}

/// A block of the source.
#[derive(Serialize)]
struct Kind {
    id: Block,
    label: String,
    has_any: bool,
}

impl<'a> OwnWords<'a> {
    pub fn of(saved: &'a Customization, sources: &'a [CustomSource]) -> Self {
        let kind = |id, label: &str, count: i64| Kind {
            id,
            label: text_with(label, &[("count", &number(count))]),
            has_any: count > 0,
        };
        Self {
            blocks: Blocks::of(saved, &Block::ALL),
            sources: sources
                .iter()
                .map(|source| {
                    let counts = &source.counts;
                    Source {
                        id: &source.guild_id,
                        name: &source.guild_name,
                        kinds: [
                            kind(
                                Block::Categories,
                                "wb_custom_kind_categories",
                                counts.categories,
                            ),
                            kind(Block::Tags, "wb_custom_kind_tags", counts.tags),
                            kind(
                                Block::CrisisTasks,
                                "wb_custom_kind_crisisTasks",
                                counts.crisis_tasks,
                            ),
                            kind(
                                Block::TaskPlans,
                                "wb_custom_kind_taskPlans",
                                counts.task_plans,
                            ),
                            kind(
                                Block::NoteTemplates,
                                "wb_custom_kind_noteTemplates",
                                counts.note_templates,
                            ),
                        ],
                    }
                })
                .collect(),
        }
    }
}
