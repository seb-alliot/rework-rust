//! What the cell sets for itself, from `/dashboard/{guild_id}/wellbeing`: its
//! settings, its words, its resources and the steps of its board.
use runique::prelude::serde_json::{Map, Value, json};

use crate::formulaires::shared::page_form::{
    List,
    Sent::{Number, Several, Toggle, Words, WordsIfAny, WordsOrNull},
    page_form,
};

/// The most of each the routes keep: `guild::wellbeing::customization` and `help`.
pub const MOST_CATEGORIES: usize = 12;
pub const MOST_TAGS: usize = 12;
pub const MOST_CRISIS_TASKS: usize = 10;
pub const MOST_PLANS: usize = 10;
pub const MOST_PLAN_TASKS: usize = 15;
pub const MOST_NOTE_TEMPLATES: usize = 10;
pub const MOST_RESOURCES: usize = 10;

page_form!(
    /// The settings of the cell. `turnsOn`: the last step of its first setup.
    CellSettings,
    "cell_settings",
    &[
        ("enabled", Toggle),
        ("turnsOn", WordsIfAny),
        ("teamUserIds", Several),
        ("teamRoleIds", Several),
        ("backupUserId", Several),
        ("directorUserIds", Several),
        ("directorRoleIds", Several),
        ("requireReason", Toggle),
        ("breakGlassApproval", Toggle),
        ("alertChannelId", WordsOrNull),
        ("alertUserIds", Several),
        ("alertEvents", Several),
        ("reportEnabled", Toggle),
        ("staleCriticalDays", Number),
        ("crisisProtocol", Toggle),
        ("followUpDays", Number),
        ("profileRetentionMonths", Number),
        ("networkPool", Toggle),
        ("sanctionSignal", Toggle),
        ("distressWatch", Toggle),
    ],
);

impl CellSettings {
    /// One backup at most, or nobody; and the cell turned on by its setup.
    pub fn completes(&self, body: &mut Map<String, Value>) {
        if let Some(backup) = body.get_mut("backupUserId") {
            *backup = backup.get_mut(0).map(Value::take).unwrap_or_default();
        }
        if body.remove("turnsOn").is_some() {
            body.insert("enabled".to_owned(), json!(true));
        }
    }
}

page_form!(
    /// The direction asks to read the cases.
    EmergencyReading,
    "emergency_reading",
    &[("reason", Words), ("subjectUserId", WordsIfAny)],
);

page_form!(
    /// The name of a step of the board.
    BoardStep,
    "board_step",
    &[("label", Words)],
);

page_form!(
    /// Where the cell sends who needs help: the whole list.
    HelpResources,
    "help_resources",
    &[],
    &[List {
        name: "resources",
        most: MOST_RESOURCES,
        fields: &[
            ("label", Words),
            ("phone", WordsOrNull),
            ("url", WordsOrNull),
            ("description", WordsOrNull),
            ("locale", WordsOrNull),
        ],
        lists: &[],
    }],
);

page_form!(
    /// The message left in a channel: one of the bot's texts, or the cell's own.
    HelpPanel,
    "help_panel",
    &[
        ("channelId", Words),
        ("template", WordsIfAny),
        ("text", Words),
    ],
);

page_form!(
    /// The categories of the cases.
    OwnCategories,
    "own_categories",
    &[],
    &[List {
        name: "categories",
        most: MOST_CATEGORIES,
        fields: &[
            ("id", Words),
            ("label", Words),
            ("template", Words),
            ("planId", WordsOrNull),
        ],
        lists: &[],
    }],
);

page_form!(
    /// The tags of the cases and of the people.
    OwnTags,
    "own_tags",
    &[],
    &[List {
        name: "tags",
        most: MOST_TAGS,
        fields: &[("id", Words), ("label", Words)],
        lists: &[],
    }],
);

page_form!(
    /// What the cell does when a case turns critical.
    OwnCrisisTasks,
    "own_crisis_tasks",
    &[],
    &[List {
        name: "crisisTasks",
        most: MOST_CRISIS_TASKS,
        fields: &[("label", Words), ("dueHours", Number)],
        lists: &[],
    }],
);

page_form!(
    /// The usual plans of tasks.
    OwnPlans,
    "own_plans",
    &[],
    &[List {
        name: "taskPlans",
        most: MOST_PLANS,
        fields: &[("id", Words), ("label", Words)],
        lists: &[List {
            name: "tasks",
            most: MOST_PLAN_TASKS,
            fields: &[("label", Words), ("dueDays", Number)],
            lists: &[],
        }],
    }],
);

page_form!(
    /// The texts a note starts from.
    OwnNoteTemplates,
    "own_note_templates",
    &[],
    &[List {
        name: "noteTemplates",
        most: MOST_NOTE_TEMPLATES,
        fields: &[("id", Words), ("label", Words), ("text", Words)],
        lists: &[],
    }],
);

page_form!(
    /// The words of another cell of the network, which replace those of this one.
    WordsImport,
    "words_import",
    &[("guildId", Words), ("kinds", Several)],
);
