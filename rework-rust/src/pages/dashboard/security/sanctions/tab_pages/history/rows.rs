//! A sanction in the list.
use std::cmp::Ordering;

use runique::prelude::*;

use crate::{
    labels::{status_label, type_label},
    saved::{Report, Sanction},
};
use pages_core::dashboard::shared::{
    forms::form_choices::SelectOption, people::shown_members::ShownMember,
    writing::translated_texts::text,
};

#[derive(Serialize)]
pub(super) struct Column {
    pub(super) field: &'static str,
    pub(super) label: String,
    /// `asc`, `desc` or none.
    pub(super) direction: &'static str,
    /// The address once it is sorted, or turned the other way.
    pub(super) sorts: String,
    pub(super) sort_title: String,
    /// The values it filters on, when it does.
    pub(super) options: Vec<SelectOption>,
    pub(super) picked: usize,
    pub(super) filter_title: String,
    /// The title of its panel.
    pub(super) filter_label: String,
    /// Offers a search among its values.
    pub(super) searchable: bool,
}

#[derive(Serialize)]
pub(super) struct Row {
    pub(super) id: String,
    pub(super) date: String,
    pub(super) kind: String,
    pub(super) archived: Option<String>,
    pub(super) locked: Option<String>,
    pub(super) target: ShownMember,
    pub(super) moderator: ShownMember,
    pub(super) duration: String,
    pub(super) status: String,
    pub(super) status_tone: &'static str,
    pub(super) report: ReportAction,
    pub(super) is_archived: bool,
}

#[derive(Serialize)]
pub(super) struct ReportAction {
    label: String,
    icon: &'static str,
    /// `primary`, `success`, `warning` or `muted`.
    tone: &'static str,
    hint: String,
    /// The dossier's address; none when the report is another's to write.
    href: Option<String>,
}

pub(super) fn value_of<'a>(sanction: &'a Sanction, key: &str) -> &'a str {
    match key {
        "type" => &sanction.kind,
        "target" => &sanction.target_user_id,
        "moderator" => &sanction.moderator_user_id,
        _ => &sanction.status,
    }
}

pub(super) fn compare(left: &Sanction, right: &Sanction, field: &str) -> Ordering {
    match field {
        "date" => left.created_at.cmp(&right.created_at),
        "duration" => left
            .duration_seconds
            .unwrap_or(0)
            .cmp(&right.duration_seconds.unwrap_or(0)),
        "type" => left.kind.cmp(&right.kind),
        "status" => left.status.cmp(&right.status),
        "target" => left
            .target_tag
            .to_lowercase()
            .cmp(&right.target_tag.to_lowercase()),
        _ => left
            .moderator_tag
            .to_lowercase()
            .cmp(&right.moderator_tag.to_lowercase()),
    }
}

/// The values a column offers, among all the sanctions, named as shown.
pub(super) fn options_of(sanctions: &[Sanction], key: &str, picked: &[&str]) -> Vec<SelectOption> {
    let mut options: Vec<SelectOption> = Vec::new();
    for sanction in sanctions {
        let value = value_of(sanction, key);
        if options.iter().any(|option| option.value == value) {
            continue;
        }
        let label = match key {
            "type" => type_label(value, None),
            "status" => status_label(value),
            "target" => sanction.target_tag.clone(),
            _ => sanction.moderator_tag.clone(),
        };
        options.push(SelectOption {
            value: value.to_string(),
            label,
            picked: picked.contains(&value),
        });
    }
    match key {
        "type" | "status" => options.sort_by(|left, right| left.value.cmp(&right.value)),
        _ => options.sort_by_key(|option| option.label.to_lowercase()),
    }
    options
}

/// What the report button of a sanction does: read it, add its proof, write
/// it, or nothing for whom it isn't to write.
pub(super) fn report_action(
    sanction: &Sanction,
    report: Option<&Report>,
    viewer: &str,
    dossier: String,
) -> ReportAction {
    match report {
        Some(report) if report.lacks_proof() => ReportAction {
            label: text("sc_add_proof"),
            icon: "alert-triangle",
            tone: "warning",
            hint: text("sc_add_proof_hint"),
            href: Some(dossier),
        },
        Some(_) => ReportAction {
            label: text("sc_view_report"),
            icon: "file-text",
            tone: "success",
            hint: text("sc_view_report_hint"),
            href: Some(dossier),
        },
        None if sanction.moderator_user_id == viewer => ReportAction {
            label: text("sc_create_report"),
            icon: "plus",
            tone: "primary",
            hint: text("sc_create_report_hint"),
            href: Some(dossier),
        },
        None => ReportAction {
            label: text("sc_report_reserved"),
            icon: "lock",
            tone: "muted",
            hint: text("sc_report_reserved_hint"),
            href: None,
        },
    }
}
