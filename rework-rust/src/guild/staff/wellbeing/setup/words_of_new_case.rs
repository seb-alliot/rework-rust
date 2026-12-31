//! What the cell set that a case takes with it: its category, the plan that comes with
//! it, and the steps of a crisis.
use runique::{prelude::serde_json::Value, translation::Lang};

use super::customization::{FIRST_CRISIS_STEPS, PlanStep, categories, crisis_steps, steps_of_plan};
use entities_support::wellbeing_config as config;

/// The categories until the cell names its own.
const FIRST_CATEGORIES: [&str; 4] = ["SOUTIEN", "MEDIATION", "SIGNALEMENT", "SUIVI"];

/// The category `sent` when the cell has it, else its first one, with the tasks of the
/// plan it comes with.
pub fn category_and_plan<'a>(
    config: Option<&'a config::Model>,
    sent: &str,
) -> (String, Vec<PlanStep<'a>>) {
    let own = categories(config.map_or(&Value::Null, |config| &config.case_categories));
    if own.is_empty() {
        let known = FIRST_CATEGORIES.into_iter().find(|id| *id == sent);
        return (known.unwrap_or(FIRST_CATEGORIES[0]).to_owned(), Vec::new());
    }
    let picked = own.iter().find(|category| category.id == sent);
    let picked = picked.unwrap_or(&own[0]);
    let plan = picked.more.plan_id.and_then(|id| steps_of_plan(config, id));
    (picked.id.to_string(), plan.unwrap_or_default())
}

/// What the cell does when a case turns critical, and the hours each step may take. The
/// first steps are written in French, as the bot writes them in the cases.
pub fn steps_of_crisis(config: Option<&config::Model>) -> Vec<(String, i64)> {
    let own = config.map(|config| crisis_steps(&config.crisis_tasks));
    let own = own.unwrap_or_default();
    if own.is_empty() {
        let lang = Lang::from("fr");
        let first = FIRST_CRISIS_STEPS.into_iter();
        return first
            .map(|(key, hours)| (lang.get(key).into_owned(), hours))
            .collect();
    }
    own.into_iter()
        .map(|step| (step.label.into_owned(), step.due_hours))
        .collect()
}
