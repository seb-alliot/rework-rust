//! How the cell names what a case is: its status, how serious it is, why it
//! was closed, and its category, the cell's own or a usual one.
use runique::chrono_tz::Tz;
use runique::prelude::*;
use std::borrow::Cow;

use crate::saved::{Customization, Event};
use tools::writing::translated_texts::{day, text, text_with};

pub const STATUSES: [&str; 3] = ["OPEN", "MONITORING", "CLOSED"];
pub const SEVERITIES: [&str; 4] = ["LOW", "NORMAL", "HIGH", "CRITICAL"];
pub const CLOSE_REASONS: [&str; 4] = ["RESOLVED", "REFERRED", "NO_FOLLOWUP", "DUPLICATE"];

pub fn status(code: &str) -> String {
    match code {
        "OPEN" => text("wb_status_open"),
        "MONITORING" => text("wb_status_monitoring"),
        "CLOSED" => text("wb_status_closed"),
        other => other.to_string(),
    }
}

pub fn severity(code: &str) -> String {
    match code {
        "LOW" => text("wb_sev_low"),
        "NORMAL" => text("wb_sev_normal"),
        "HIGH" => text("wb_sev_high"),
        "CRITICAL" => text("wb_sev_critical"),
        other => other.to_string(),
    }
}

/// `UNSPECIFIED` is a case closed without a reason.
pub fn close_reason(code: &str) -> String {
    match code {
        "RESOLVED" => text("wb_close_resolved"),
        "REFERRED" => text("wb_close_referred"),
        "NO_FOLLOWUP" => text("wb_close_no_followup"),
        "DUPLICATE" => text("wb_close_duplicate"),
        "UNSPECIFIED" => text("wb_close_unspecified"),
        other => other.to_string(),
    }
}

fn usual_category(id: &str) -> Option<String> {
    match id {
        "SOUTIEN" => Some(text("wb_cat_soutien")),
        "MEDIATION" => Some(text("wb_cat_mediation")),
        "SIGNALEMENT" => Some(text("wb_cat_signalement")),
        "SUIVI" => Some(text("wb_cat_suivi")),
        _ => None,
    }
}

/// A category offered; `template`: what the summary starts from; `plan_id`: the plan
/// of tasks such a case starts with.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offered<'a> {
    pub id: &'a str,
    pub label: Cow<'a, str>,
    pub template: Cow<'a, str>,
    pub plan_id: Option<&'a str>,
}

/// The cell's categories, or the usual ones while it wrote none, with the outline of
/// the summary each one proposes.
pub fn offered_categories(custom: &Customization) -> Vec<Offered<'_>> {
    if !custom.categories.is_empty() {
        let own = custom.categories.iter().map(|category| Offered {
            id: &category.id,
            label: Cow::Borrowed(&category.label),
            template: Cow::Borrowed(&category.template),
            plan_id: category.plan_id.as_deref(),
        });
        return own.collect();
    }
    [
        ("SOUTIEN", "wb_cat_soutien", "wb_tpl_soutien"),
        ("MEDIATION", "wb_cat_mediation", "wb_tpl_mediation"),
        ("SIGNALEMENT", "wb_cat_signalement", "wb_tpl_signalement"),
        ("SUIVI", "wb_cat_suivi", "wb_tpl_suivi"),
    ]
    .into_iter()
    .map(|(id, label, outline)| Offered {
        id,
        label: text(label).into(),
        template: text(outline).into(),
        plan_id: None,
    })
    .collect()
}

/// The cell's own name for it. The usual ones are offered while the cell wrote
/// none, and still name the cases filed under them; any other is one the cell
/// removed since.
pub fn category<'a>(custom: &'a Customization, id: &str) -> Cow<'a, str> {
    custom
        .categories
        .iter()
        .find(|category| category.id == id)
        .map(|category| Cow::Borrowed(category.label.as_str()))
        .or_else(|| usual_category(id).map(Cow::Owned))
        .unwrap_or_else(|| text("wb_cat_other").into())
}

/// The tone of a `badge` for a status.
pub fn status_tone(code: &str) -> &'static str {
    match code {
        "OPEN" => "primary",
        "MONITORING" => "warning",
        _ => "neutral",
    }
}

pub fn severity_tone(code: &str) -> &'static str {
    match code {
        "LOW" => "success",
        "HIGH" => "warning",
        "CRITICAL" => "danger",
        _ => "neutral",
    }
}

/// What an entry of a case's history says was done.
pub fn event(event: &Event, zone: &Tz) -> String {
    let from = event.from_value.as_deref();
    let to = event.to_value.as_deref().filter(|value| !value.is_empty());
    let count = event.to_value.as_deref().unwrap_or("0");
    match (event.kind.as_str(), to) {
        ("CREATED", Some("DISCORD")) => text("wb_ev_created_discord"),
        ("CREATED", Some("TICKET")) => text("wb_ev_created_ticket"),
        ("CREATED", Some("DISTRESS")) => text("wb_ev_created_distress"),
        ("CREATED", _) => text("wb_ev_created"),
        ("STATUS", _) => text_with(
            "wb_ev_status",
            &[
                ("from", &status(from.unwrap_or_default())),
                ("to", &status(to.unwrap_or_default())),
            ],
        ),
        ("SEVERITY", _) => text_with(
            "wb_ev_severity",
            &[
                ("from", &severity(from.unwrap_or_default())),
                ("to", &severity(to.unwrap_or_default())),
            ],
        ),
        ("ASSIGNEE", Some(_)) => text("wb_ev_assignee"),
        ("ASSIGNEE", None) => text("wb_ev_assignee_cleared"),
        ("REVIEW", Some(date)) => {
            let date = DateTime::parse_from_rfc3339(date).map_or_else(
                |_| date.to_string(),
                |date| day(&date.with_timezone(&Utc), zone),
            );
            text_with("wb_ev_review", &[("date", &date)])
        }
        ("REVIEW", None) => text("wb_ev_review_cleared"),
        ("NOTE", Some("NETWORK")) => text("wb_ev_note_network"),
        ("NOTE", _) => text("wb_ev_note"),
        ("RESOURCES_SENT", _) => text_with("wb_ev_resources_sent", &[("count", count)]),
        ("REMINDER", Some("follow_up")) => text("wb_ev_reminder_follow_up"),
        ("REMINDER", _) => text("wb_ev_reminder"),
        ("ATTACHMENT_ADDED", _) => text("wb_ev_attachment_added"),
        ("ATTACHMENT_REMOVED", _) => text("wb_ev_attachment_removed"),
        ("VIEWED", Some("EMERGENCY")) => text("wb_ev_viewed_emergency"),
        ("VIEWED", Some("NETWORK")) => text("wb_ev_viewed_network"),
        ("VIEWED", _) => text("wb_ev_viewed"),
        ("TRASHED", _) => text("wb_ev_trashed"),
        ("RESTORED", _) => text("wb_ev_restored"),
        ("EXTENDED", _) => text("wb_ev_extended"),
        ("EXPORTED", _) => text("wb_ev_exported"),
        ("TASK_ADDED", _) => text("wb_ev_task_added"),
        ("TASK_DONE", _) => text("wb_ev_task_done"),
        ("TASK_REOPENED", _) => text("wb_ev_task_reopened"),
        ("TASK_REMOVED", _) => text("wb_ev_task_removed"),
        ("PURGE_REQUESTED", _) => text("wb_ev_purge_requested"),
        ("CLOSED_REASON", _) => text_with(
            "wb_ev_closed_reason",
            &[("reason", &close_reason(to.unwrap_or_default()))],
        ),
        ("NOTE_EDITED", _) => text("wb_ev_note_edited"),
        ("REPORTER_REPLY", Some("CLEARED")) => text("wb_ev_reporter_reply_cleared"),
        ("REPORTER_REPLY", _) => text("wb_ev_reporter_reply"),
        ("REPORTER_MESSAGE", _) => text("wb_ev_reporter_message"),
        ("CRISIS_PROTOCOL", _) => text_with("wb_ev_crisis_protocol", &[("count", count)]),
        ("SANCTION", _) => text("wb_ev_sanction"),
        ("NETWORK_REFERENT", Some(_)) => text("wb_ev_network_referent"),
        ("NETWORK_REFERENT", None) => text("wb_ev_network_referent_cleared"),
        ("STAGE", Some(name)) => text_with("wb_ev_stage", &[("name", name)]),
        ("STAGE", None) => text("wb_ev_stage_cleared"),
        ("TAGS", Some(names)) => text_with("wb_ev_tags", &[("names", names)]),
        ("TAGS", None) => text("wb_ev_tags_cleared"),
        (other, _) => other.to_string(),
    }
}
