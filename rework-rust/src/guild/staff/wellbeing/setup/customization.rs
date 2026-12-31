//! What the cell names itself: its categories, the steps of a crisis, its
//! plans, its tags, its note templates and the columns of its board. Read from
//! the database, they are checked again.
//!
//! The cells they can be copied from are in `network_words`, the writes in
//! `customization_changes`.
use std::borrow::Cow;

use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    translation::t,
};

use base_security::crypto::{hex, random_bytes};
use base_writing::sent_values::cut_text;
use entities_support::wellbeing_config as config;

/// The longest text of a template.
const LONGEST_TEMPLATE: usize = 2000;
const LONGEST_STEP: usize = 200;

/// The steps of a crisis until the cell writes its own, by the key of their
/// text, and the hours each one may take.
pub(super) const FIRST_CRISIS_STEPS: [(&str, i64); 5] = [
    ("api.wellbeing_crisis_contact", 2),
    ("api.wellbeing_crisis_resources", 2),
    ("api.wellbeing_crisis_management", 4),
    ("api.wellbeing_crisis_note", 24),
    ("api.wellbeing_crisis_review", 48),
];

/// How many of each a cell wrote.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    categories: usize,
    crisis_tasks: usize,
    task_plans: usize,
    tags: usize,
    note_templates: usize,
}

/// Something the cell named, with what goes with it.
#[derive(Serialize)]
pub struct Labeled<'a, More = Nothing> {
    pub id: Cow<'a, str>,
    pub label: &'a str,
    #[serde(flatten)]
    pub(super) more: More,
}

#[derive(Serialize)]
pub struct Nothing {}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfCategory<'a> {
    template: &'a str,
    pub(super) plan_id: Option<&'a str>,
}

#[derive(Serialize)]
pub struct OfPlan<'a> {
    tasks: Vec<PlanStep<'a>>,
}

/// A task of a plan, and in how many days it is due.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanStep<'a> {
    pub label: &'a str,
    pub due_days: Option<i64>,
}

#[derive(Serialize)]
pub struct OfNoteTemplate<'a> {
    text: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step<'a> {
    pub(super) label: Cow<'a, str>,
    pub(super) due_hours: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Customization<'a> {
    categories: Vec<Labeled<'a, OfCategory<'a>>>,
    crisis_tasks: Vec<Step<'a>>,
    /// Whether the steps of a crisis are the first ones.
    crisis_default: bool,
    task_plans: Vec<Labeled<'a, OfPlan<'a>>>,
    tags: Vec<Labeled<'a>>,
    note_templates: Vec<Labeled<'a, OfNoteTemplate<'a>>>,
}

impl<'a> Customization<'a> {
    pub fn of(config: Option<&'a config::Model>) -> Self {
        let read = |list: fn(&config::Model) -> &Value| config.map_or(&Value::Null, list);
        let mut steps = crisis_steps(read(|config| &config.crisis_tasks));
        let crisis_default = steps.is_empty();
        if crisis_default {
            let first = FIRST_CRISIS_STEPS.into_iter();
            steps.extend(first.map(|(key, due_hours)| Step {
                label: t(key),
                due_hours,
            }));
        }
        Self {
            categories: categories(read(|config| &config.case_categories)),
            crisis_tasks: steps,
            crisis_default,
            task_plans: task_plans(read(|config| &config.task_plans)),
            tags: tags_of(config),
            note_templates: note_templates(read(|config| &config.note_templates)),
        }
    }
}

impl Customization<'_> {
    /// The first steps of a crisis don't count: every cell has them.
    pub fn counts(&self) -> Counts {
        let own_steps = if self.crisis_default {
            0
        } else {
            self.crisis_tasks.len()
        };
        Counts {
            categories: self.categories.len(),
            crisis_tasks: own_steps,
            task_plans: self.task_plans.len(),
            tags: self.tags.len(),
            note_templates: self.note_templates.len(),
        }
    }
}

/// The tags of the cell.
pub fn tags_of(config: Option<&config::Model>) -> Vec<Labeled<'_>> {
    tags(config.map_or(&Value::Null, |config| &config.case_tags))
}

/// The tasks of the plan `id`.
pub fn steps_of_plan<'a>(config: Option<&'a config::Model>, id: &str) -> Option<Vec<PlanStep<'a>>> {
    let plans = task_plans(&config?.task_plans);
    Some(plans.into_iter().find(|plan| plan.id == id)?.more.tasks)
}

pub fn categories(list: &Value) -> Vec<Labeled<'_, OfCategory<'_>>> {
    labeled(list, 12, 40, is_id, |raw| {
        let template = raw.get("template").and_then(Value::as_str);
        Some(OfCategory {
            template: cut_text(template.unwrap_or_default().trim(), LONGEST_TEMPLATE),
            plan_id: raw
                .get("planId")
                .and_then(Value::as_str)
                .filter(|id| is_id(id)),
        })
    })
}

pub fn task_plans(list: &Value) -> Vec<Labeled<'_, OfPlan<'_>>> {
    labeled(list, 10, 40, is_id, |raw| {
        let tasks = plan_steps(raw.get("tasks")?);
        (!tasks.is_empty()).then_some(OfPlan { tasks })
    })
}

pub fn tags(list: &Value) -> Vec<Labeled<'_>> {
    labeled(list, 12, 30, is_id, |_| Some(Nothing {}))
}

pub fn note_templates(list: &Value) -> Vec<Labeled<'_, OfNoteTemplate<'_>>> {
    labeled(list, 10, 40, is_id, |raw| {
        let text = trimmed(raw.get("text"), LONGEST_TEMPLATE)?;
        Some(OfNoteTemplate { text })
    })
}

/// The columns the cell added to its board.
pub fn board_columns(config: Option<&config::Model>) -> Vec<Labeled<'_>> {
    columns(config.map_or(&Value::Null, |config| &config.board_columns))
}

pub fn columns(columns: &Value) -> Vec<Labeled<'_>> {
    let is_column = |id: &str| is_id(id) && !id.bytes().any(|byte| byte.is_ascii_uppercase());
    labeled(columns, 6, 40, is_column, |_| Some(Nothing {}))
}

/// The names of a list: `most` at the most, each one once whatever its case.
/// `more` reads what goes with a name, `None` to leave it out.
fn labeled<'a, More>(
    list: &'a Value,
    most: usize,
    longest: usize,
    is_id: impl Fn(&str) -> bool,
    more: impl Fn(&'a Map<String, Value>) -> Option<More>,
) -> Vec<Labeled<'a, More>> {
    let mut items: Vec<Labeled<'a, More>> = Vec::new();
    let mut names: HashSet<String> = HashSet::new();
    for raw in objects(list) {
        if items.len() >= most {
            break;
        }
        let Some(label) = trimmed(raw.get("label"), longest) else {
            continue;
        };
        let name = label.to_lowercase();
        if names.contains(&name) {
            continue;
        }
        let Some(more) = more(raw) else {
            continue;
        };
        let id = raw
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| is_id(id) && items.iter().all(|item| item.id != **id));
        names.insert(name);
        items.push(Labeled {
            id: id.map_or_else(|| new_id().into(), Cow::Borrowed),
            label,
            more,
        });
    }
    items
}

pub fn crisis_steps(list: &Value) -> Vec<Step<'_>> {
    objects(list)
        .filter_map(|raw| {
            Some(Step {
                label: trimmed(raw.get("label"), LONGEST_STEP)?.into(),
                due_hours: whole_number_within(raw.get("dueHours"), (1, 168), 24),
            })
        })
        .take(10)
        .collect()
}

fn plan_steps(list: &Value) -> Vec<PlanStep<'_>> {
    objects(list)
        .filter_map(|raw| {
            let label = trimmed(raw.get("label"), LONGEST_STEP)?;
            let due = raw.get("dueDays").filter(|days| !days.is_null());
            let due_days = due.map(|days| whole_number_within(Some(days), (0, 90), 0));
            Some(PlanStep { label, due_days })
        })
        .take(15)
        .collect()
}

pub fn objects(list: &Value) -> impl Iterator<Item = &Map<String, Value>> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
}

/// A text without the spaces around it, cut to `longest`; `None` without any.
pub fn trimmed(value: Option<&Value>, longest: usize) -> Option<&str> {
    let text = value?.as_str()?.trim();
    (!text.is_empty()).then(|| cut_text(text, longest))
}

/// The nearest whole number within `least` and `most`, `usual` for anything
/// else than a number.
fn whole_number_within(value: Option<&Value>, (least, most): (i64, i64), usual: i64) -> i64 {
    let number = value.and_then(Value::as_f64);
    number.map_or(usual, |number| {
        ((number + 0.5).floor() as i64).clamp(least, most)
    })
}

fn is_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// For an entry saved without one.
fn new_id() -> String {
    random_bytes::<4>().map_or_else(String::new, |bytes| hex(&bytes))
}
