//! What makes a scenario playable. The bot stores the steps as they are sent
//! and reads them again at each session: a step it can't read stops the
//! session halfway, so it is refused here.
use runique::{
    prelude::serde_json::{Value, json},
    translation::{t, tf},
};

const MOST_STEPS: usize = 30;
const LONGEST_DELAY: f64 = 600.0;
const MOST_POINTS: f64 = 100.0;
/// What a moderator in training can answer to an incident.
const ACTIONS: [&str; 8] = [
    "IGNORE", "DELETE", "WARN", "MUTE", "KICK", "BAN", "ESCALATE", "REPLY",
];
const MUTE: &str = "MUTE";

/// What is wrong in a scenario, each with its code and the step it is about.
/// Empty for a scenario that can be saved.
pub fn issues_of(title: &str, steps: &[Value]) -> Vec<Value> {
    let mut issues = Vec::new();
    if title.trim().is_empty() {
        issues.push(issue("NO_TITLE", t("api.scenario_no_title"), None));
    }
    if steps.is_empty() {
        issues.push(issue("NO_STEPS", t("api.scenario_no_steps"), None));
    }
    if steps.len() > MOST_STEPS {
        let why = tf("api.scenario_too_many_steps", &[MOST_STEPS]);
        issues.push(issue("TOO_MANY_STEPS", why, None));
    }
    for step in steps {
        check_step(step, &mut issues);
    }
    issues
}

fn check_step(step: &Value, issues: &mut Vec<Value>) {
    let step_id = step.get("id").and_then(Value::as_str);
    let mut found = |code: &str, why: String| issues.push(issue(code, why, step_id));

    // Kept with each answer of a session: the bot can't do without them.
    let is_named = step_id.is_some() && step.get("kind").is_some_and(Value::is_string);
    if !is_named {
        found("BAD_STEP", t("api.scenario_bad_step").into());
    }
    if is_blank(step.get("content")) {
        found("EMPTY_CONTENT", t("api.scenario_empty_content").into());
    }
    if is_blank(step.get("authorName")) {
        found("NO_AUTHOR", t("api.scenario_no_author").into());
    }
    let points = step.get("points").and_then(Value::as_f64);
    if !points.is_some_and(|points| points > 0.0 && points <= MOST_POINTS) {
        found("BAD_POINTS", tf("api.scenario_bad_points", &[MOST_POINTS]));
    }
    let delay = step.get("delaySeconds").and_then(Value::as_f64);
    if !delay.is_some_and(|delay| (0.0..=LONGEST_DELAY).contains(&delay)) {
        found("BAD_DELAY", tf("api.scenario_bad_delay", &[LONGEST_DELAY]));
    }
    let expected = step.get("expected");
    let action = expected.and_then(|expected| expected.get("action")?.as_str());
    if !action.is_some_and(|action| ACTIONS.contains(&action)) {
        found("BAD_ACTION", t("api.scenario_bad_action").into());
    }
    // A mute expected without a duration couldn't be scored.
    let minutes = expected.and_then(|expected| expected.get("muteMinutes")?.as_f64());
    if action == Some(MUTE) && !minutes.is_some_and(|minutes| minutes != 0.0) {
        found(
            "MUTE_WITHOUT_DURATION",
            t("api.scenario_mute_without_duration").into(),
        );
    }
}

/// Whether a text is missing, or holds nothing but spaces.
fn is_blank(text: Option<&Value>) -> bool {
    text.and_then(Value::as_str)
        .is_none_or(|text| text.trim().is_empty())
}

fn issue(code: &str, message: impl Into<String>, step_id: Option<&str>) -> Value {
    let message: String = message.into();
    match step_id {
        Some(step_id) => json!({ "code": code, "message": message, "stepId": step_id }),
        None => json!({ "code": code, "message": message }),
    }
}
