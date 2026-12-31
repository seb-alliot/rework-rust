//! The steps a candidate goes through, as the form they answered sets them.
// Bot: `packages/shared/src/recruitmentFlow.ts`.
use runique::prelude::serde_json::Value;

use base_writing::sent_values::cut_text;

const MOST_STEPS: usize = 10;
const LONGEST_NAME: usize = 60;
const LONGEST_TRIAL: i64 = 365;
/// The one step of a form that sets none.
const USUAL: &str = "Entretien oral";

#[derive(Clone)]
pub struct Step {
    pub name: String,
    /// Opens a ticket with the candidate, one for the whole application.
    pub has_ticket: bool,
}

pub struct Steps {
    /// None: who is accepted is taken at once.
    pub steps: Vec<Step>,
    pub grade: Option<String>,
    pub trial_days: Option<i32>,
}

impl Steps {
    pub fn read(flow: Option<&Value>) -> Self {
        let flow = flow.unwrap_or(&Value::Null);
        let Some(steps) = flow["steps"].as_array() else {
            let usual = Step {
                name: USUAL.to_string(),
                has_ticket: true,
            };
            return Self {
                steps: vec![usual],
                grade: None,
                trial_days: None,
            };
        };
        let named = steps.iter().filter_map(|step| {
            let name = cut_text(step["name"].as_str()?.trim(), LONGEST_NAME);
            (!name.is_empty()).then(|| Step {
                name: name.to_string(),
                has_ticket: step["ticket"] == true,
            })
        });
        let grade = flow["grade"].as_str().map(str::trim);
        let days = flow["testingDays"].as_i64();
        Self {
            steps: named.take(MOST_STEPS).collect(),
            grade: grade.filter(|grade| !grade.is_empty()).map(str::to_string),
            trial_days: days.map(|days| days.clamp(0, LONGEST_TRIAL) as i32),
        }
    }
}
