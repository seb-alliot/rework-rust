//! What the member put aside in the home page's to-do list
//! (`normalizeHomeTodoPrefs` of `packages/contracts`).
use runique::prelude::{
    DateTime, HashSet,
    serde_json::{Map, Value, json},
};

use base::common::writing::format::strings_in;

/// The subjects of the list. The first two can only be snoozed: hiding for good
/// a bot without its permissions would be forgetting it.
const TASKS: [&str; 17] = [
    "bot_permissions",
    "broken_references",
    "tickets_pending_validation",
    "tickets_unclaimed",
    "ban_appeals_pending",
    "sanction_reports_missing",
    "admin_requests_pending",
    "alt_detections",
    "alt_links_pending",
    "absences_pending",
    "staff_tasks_mine",
    "polls_unvoted",
    "meetings_upcoming",
    "recruitment_pending",
    "suggestions_pending",
    "channel_health_alerts",
    "workflow_failures",
];
const ONLY_SNOOZED: usize = 2;

/// The most steps of the setup put aside.
const MAX_SETUP: usize = 50;

/// `saved` in the form the dashboard knows, without the rest.
pub fn normalized(saved: &Value) -> Value {
    json!({
        "hiddenTasks": distinct(saved, "hiddenTasks", |key| TASKS[ONLY_SNOOZED..].contains(&key)),
        "snoozedTasks": snoozed(saved),
        "hiddenSetup": distinct(saved, "hiddenSetup", is_setup_step)
            .into_iter()
            .take(MAX_SETUP)
            .collect::<Vec<_>>(),
        "setupHidden": saved.get("setupHidden") == Some(&Value::Bool(true)),
    })
}

fn distinct<'a>(saved: &'a Value, list: &str, is_valid: fn(&str) -> bool) -> Vec<&'a str> {
    let mut known = HashSet::new();
    saved
        .get(list)
        .into_iter()
        .flat_map(strings_in)
        .filter(|key| is_valid(key) && known.insert(*key))
        .collect()
}

/// The subjects hidden until their count grows, with the count and the date.
fn snoozed(saved: &Value) -> Map<String, Value> {
    saved
        .get("snoozedTasks")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(key, _)| TASKS.contains(&key.as_str()))
        .filter_map(|(key, task)| {
            let count = task.get("count")?.as_f64().filter(|count| *count >= 0.0)?;
            let at = task.get("at")?.as_str()?;
            DateTime::parse_from_rfc3339(at).ok()?;
            Some((key.clone(), json!({ "count": count as u64, "at": at })))
        })
        .collect()
}

fn is_setup_step(key: &str) -> bool {
    (1..=40).contains(&key.len())
        && key
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
