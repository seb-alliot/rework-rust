//! What a candidate goes through once they answered a form.
// Bot: recruitmentFlow.ts of the shared package.
use runique::prelude::serde_json::{Value, json};

use base_writing::sent_values::{cut_text, text};

const MOST_STEPS: usize = 10;
const LONGEST_NAME: usize = 60;
const LONGEST_TRIAL: i64 = 365;

/// The steps, the grade given and the days of trial that were sent; `None` for the usual
/// ones.
pub(super) fn read(sent: &Value) -> Option<Value> {
    let steps = sent.get("steps")?.as_array()?.iter();
    let steps = steps.map(|step| (cut_text(text(step.get("name")), LONGEST_NAME), step));
    let steps = steps.filter(|(name, _)| !name.is_empty());
    let steps: Vec<Value> = steps
        .take(MOST_STEPS)
        .map(|(name, step)| json!({ "name": name, "ticket": step["ticket"] == true }))
        .collect();
    let grade = Some(text(sent.get("grade"))).filter(|grade| !grade.is_empty());
    let days = sent.get("testingDays").and_then(Value::as_i64);
    Some(json!({
        "steps": steps,
        "grade": grade,
        "testingDays": days.map(|days| days.clamp(0, LONGEST_TRIAL)),
    }))
}
