//! What the cell names itself: its categories, the steps of a crisis, its
//! plans, its tags, its note templates and the columns of its board. Read from
//! the database, they are checked again.
//!
//! `GET /wellbeing/customization/sources`: the cells of the network they can
//! be copied from: names, never a case. The writes are in
//! `customization_changes`.
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use crate::{Cell, cases::network_cases::sharing_cells};
use base::{
    common::{
        security::crypto::{hex, random_bytes},
        web::{response::Failure, sent_values::cut_text},
    },
    discord::server_content::server,
};
use entities_support::wellbeing_config as config;
use guild_core::access::InGuild;

/// The longest text of a template.
const LONGEST_TEMPLATE: usize = 2000;
const LONGEST_STEP: usize = 200;

/// The steps of a crisis until the cell writes its own, and the hours each one
/// may take.
const FIRST_CRISIS_STEPS: [(&str, i64); 5] = [
    (
        "Contacter la personne concernée et vérifier sa sécurité immédiate",
        2,
    ),
    (
        "Lui transmettre les ressources d'urgence (numéros d'écoute, secours)",
        2,
    ),
    ("Prévenir la direction si un danger immédiat est en jeu", 4),
    ("Consigner les échanges dans une note du dossier", 24),
    ("Faire le point avec un autre membre de la cellule", 48),
];

/// Something the cell named, with what goes with it.
#[derive(Serialize)]
pub struct Labeled {
    pub id: String,
    pub label: String,
    #[serde(flatten)]
    more: Map<String, Value>,
}

#[derive(Serialize)]
pub struct Step {
    label: String,
    #[serde(rename = "dueHours")]
    due_hours: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Customization {
    categories: Vec<Labeled>,
    crisis_tasks: Vec<Step>,
    /// Whether the steps of a crisis are the first ones.
    crisis_default: bool,
    task_plans: Vec<Labeled>,
    pub tags: Vec<Labeled>,
    note_templates: Vec<Labeled>,
}

impl Customization {
    pub fn of(config: Option<&config::Model>) -> Self {
        let read = |list: fn(&config::Model) -> &Value| config.map_or(&Value::Null, list);
        let steps = crisis_steps(read(|config| &config.crisis_tasks));
        let crisis_default = steps.is_empty();
        Self {
            categories: categories(read(|config| &config.case_categories)),
            crisis_tasks: if crisis_default {
                FIRST_CRISIS_STEPS
                    .iter()
                    .map(|(label, due_hours)| Step {
                        label: (*label).to_owned(),
                        due_hours: *due_hours,
                    })
                    .collect()
            } else {
                steps
            },
            crisis_default,
            task_plans: task_plans(read(|config| &config.task_plans)),
            tags: tags(read(|config| &config.case_tags)),
            note_templates: note_templates(read(|config| &config.note_templates)),
        }
    }

    /// The tasks of the plan `id`, and in how many days each one is due.
    pub fn plan(&self, id: &str) -> Option<Vec<(String, Option<i64>)>> {
        let plan = self.task_plans.iter().find(|plan| plan.id == id)?;
        let tasks = objects(plan.more.get("tasks")?);
        let tasks = tasks.filter_map(|task| {
            let label = task.get("label")?.as_str()?.to_owned();
            Some((label, task.get("dueDays").and_then(Value::as_i64)))
        });
        Some(tasks.collect())
    }
}

pub fn categories(list: &Value) -> Vec<Labeled> {
    labeled(list, 12, 40, is_id, |raw| {
        let template = raw.get("template").and_then(Value::as_str);
        let template = cut_text(template.unwrap_or_default().trim(), LONGEST_TEMPLATE);
        let plan = raw
            .get("planId")
            .and_then(Value::as_str)
            .filter(|id| is_id(id));
        Some(json!({ "template": template, "planId": plan }))
    })
}

pub fn task_plans(list: &Value) -> Vec<Labeled> {
    labeled(list, 10, 40, is_id, |raw| {
        let steps = plan_steps(raw.get("tasks").unwrap_or(&Value::Null));
        (!steps.is_empty()).then(|| json!({ "tasks": steps }))
    })
}

pub fn tags(list: &Value) -> Vec<Labeled> {
    labeled(list, 12, 30, is_id, |_| Some(json!({})))
}

pub fn note_templates(list: &Value) -> Vec<Labeled> {
    labeled(list, 10, 40, is_id, |raw| {
        let text = trimmed(raw.get("text"), LONGEST_TEMPLATE)?;
        Some(json!({ "text": text }))
    })
}

/// The columns the cell added to its board.
pub fn board_columns(config: Option<&config::Model>) -> Vec<Labeled> {
    columns(config.map_or(&Value::Null, |config| &config.board_columns))
}

pub fn columns(columns: &Value) -> Vec<Labeled> {
    let is_column = |id: &str| is_id(id) && !id.bytes().any(|byte| byte.is_ascii_uppercase());
    labeled(columns, 6, 40, is_column, |_| Some(json!({})))
}

/// The names of a list: `most` at the most, each one once whatever its case.
/// `more` reads what goes with a name, `None` to leave it out.
fn labeled(
    list: &Value,
    most: usize,
    longest: usize,
    is_id: impl Fn(&str) -> bool,
    more: impl Fn(&Map<String, Value>) -> Option<Value>,
) -> Vec<Labeled> {
    let mut items: Vec<Labeled> = Vec::new();
    let mut names: HashSet<String> = HashSet::new();
    for raw in objects(list) {
        if items.len() >= most {
            break;
        }
        let Some(label) = trimmed(raw.get("label"), longest) else {
            continue;
        };
        if names.contains(&label.to_lowercase()) {
            continue;
        }
        let Some(Value::Object(more)) = more(raw) else {
            continue;
        };
        let id = raw
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| is_id(id) && items.iter().all(|item| item.id != **id));
        names.insert(label.to_lowercase());
        items.push(Labeled {
            id: id.map_or_else(new_id, str::to_owned),
            label: label.to_owned(),
            more,
        });
    }
    items
}

pub fn crisis_steps(list: &Value) -> Vec<Step> {
    objects(list)
        .filter_map(|raw| {
            Some(Step {
                label: trimmed(raw.get("label"), LONGEST_STEP)?.to_owned(),
                due_hours: whole_number_within(raw.get("dueHours"), (1, 168), 24),
            })
        })
        .take(10)
        .collect()
}

fn plan_steps(list: &Value) -> Vec<Value> {
    objects(list)
        .filter_map(|raw| {
            let label = trimmed(raw.get("label"), LONGEST_STEP)?;
            let due = raw.get("dueDays").filter(|days| !days.is_null());
            let due = due.map(|days| whole_number_within(Some(days), (0, 90), 0));
            Some(json!({ "label": label, "dueDays": due }))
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

/// `GET /wellbeing/customization/sources`.
pub async fn read_sources(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team(&engine.db, member).await?;
    let mut sources = Vec::new();
    for config in sharing_cells(&engine.db, cell.guild_id()).await? {
        if config.guild_id == cell.guild_id() {
            continue;
        }
        let theirs = Customization::of(Some(&config));
        // Its name only helps to choose.
        let server = server::server(&config.guild_id).await.ok();
        let name = server.as_deref().and_then(Option::as_ref);
        sources.push(json!({
            "guildName": name.map_or(config.guild_id.as_str(), |server| &server.name),
            "guildId": config.guild_id,
            "counts": {
                "categories": theirs.categories.len(),
                "crisisTasks": if theirs.crisis_default { 0 } else { theirs.crisis_tasks.len() },
                "taskPlans": theirs.task_plans.len(),
                "tags": theirs.tags.len(),
                "noteTemplates": theirs.note_templates.len(),
            },
        }));
    }
    Ok(Json(json!({ "sources": sources })).into_response())
}
