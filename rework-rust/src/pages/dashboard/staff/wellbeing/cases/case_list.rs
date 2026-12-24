//! The cases of the cell as a list: one line by case, what the filters count,
//! and the bin.
use chrono_tz::Tz;
use runique::prelude::*;

use super::labels;
use crate::saved::{CaseHeader, Customization, Status};
use pages_core::dashboard::shared::writing::translated_texts::{day, number, text, text_with};

/// A request to erase a case from the bin is to make again after this long, as
/// the bot counts it.
const ERASING_ASKED_FOR: chrono::Duration = chrono::Duration::hours(72);

/// As `wb_case_list` of `components/wellbeing/case_list.html` takes it.
#[derive(Serialize)]
pub struct CaseList {
    rows: Vec<Row>,
    figures: [Figure; 4],
    filters: Vec<Filter>,
    /// The cell's tags, to keep the cases that bear one.
    tags: Vec<Tag>,
    sorts: [Sort; 3],
    /// A case to open on arrival, as a link asked.
    asked: Option<String>,
}

#[derive(Serialize)]
struct Figure {
    /// What the script counts again once a case changed.
    counts: &'static str,
    label: String,
    value: String,
    icon: &'static str,
    tone: &'static str,
}

#[derive(Serialize)]
struct Filter {
    id: &'static str,
    label: String,
    /// The bin counts nothing: it is read when opened.
    count: Option<String>,
    is_picked: bool,
}

#[derive(Serialize)]
struct Sort {
    id: &'static str,
    label: String,
}

#[derive(Serialize)]
pub struct Tag {
    pub id: String,
    pub label: String,
}

/// A case in the list. The script filters and sorts on what it says of itself.
#[derive(Serialize)]
pub struct Row {
    id: String,
    title: String,
    subject: String,
    /// Empty for someone who isn't a member of the server.
    subject_id: String,
    category: String,
    status: String,
    status_label: String,
    status_tone: &'static str,
    severity: String,
    severity_label: String,
    severity_tone: &'static str,
    tags: Vec<Tag>,
    stage: String,
    is_report: bool,
    is_mine: bool,
    is_review_due: bool,
    needs_triage: bool,
    is_subject_in_cell: bool,
    /// The instants the script sorts on; `review_at` empty without one.
    review_at: String,
    updated_at: String,
}

impl Row {
    pub fn of(
        case: &CaseHeader,
        custom: &Customization,
        viewer: &str,
        now: &DateTime<Utc>,
    ) -> Self {
        let instant =
            |date: &DateTime<Utc>| date.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        Self {
            id: case.id.clone(),
            title: case.title.clone(),
            subject: case.subject_name.clone(),
            subject_id: case.subject_user_id.clone().unwrap_or_default(),
            category: labels::category(custom, &case.category),
            status: case.status.clone(),
            status_label: labels::status(&case.status),
            status_tone: labels::status_tone(&case.status),
            severity: case.severity.clone(),
            severity_label: labels::severity(&case.severity),
            severity_tone: labels::severity_tone(&case.severity),
            tags: tags_of(custom, &case.tag_ids),
            stage: case.stage.clone().unwrap_or_default(),
            is_report: case.source == "DISCORD",
            is_mine: case.assignee_id.as_deref() == Some(viewer),
            is_review_due: case.is_review_due(now),
            needs_triage: case.needs_triage(),
            is_subject_in_cell: case.subject_is_team_member,
            review_at: case.review_at.as_ref().map(instant).unwrap_or_default(),
            updated_at: instant(&case.updated_at),
        }
    }
}

/// The tags put on a case that the cell still has, in the cell's order.
pub fn tags_of(custom: &Customization, ids: &[String]) -> Vec<Tag> {
    custom
        .tags
        .iter()
        .filter(|tag| ids.contains(&tag.id))
        .map(|tag| Tag {
            id: tag.id.clone(),
            label: tag.label.clone(),
        })
        .collect()
}

impl CaseList {
    pub fn of(
        cases: &[CaseHeader],
        status: &Status,
        custom: &Customization,
        viewer: &str,
        asked: Option<&str>,
    ) -> Self {
        let now = Utc::now();
        let count = |keeps: &dyn Fn(&CaseHeader) -> bool| {
            cases.iter().filter(|case| keeps(case)).count() as i64
        };
        let active = count(&CaseHeader::is_active);
        let closed = cases.len() as i64 - active;
        let triage = count(&CaseHeader::needs_triage);
        let mine = count(&|case| case.is_active() && case.assignee_id.as_deref() == Some(viewer));
        let urgent = count(&|case| {
            case.is_active() && matches!(case.severity.as_str(), "HIGH" | "CRITICAL")
        });
        let review_due = count(&|case| case.is_review_due(&now));
        let figure = |counts, label: &str, value, icon, tone| Figure {
            counts,
            label: text(label),
            value: number(value),
            icon,
            tone,
        };
        let filter = |id, label: &str, count: Option<i64>| Filter {
            id,
            label: text(label),
            count: count.map(number),
            is_picked: id == "active",
        };
        let filters = [
            // Kept once the reports are turned off while some still wait.
            (status.report_enabled || triage > 0)
                .then(|| filter("triage", "wb_filter_triage", Some(triage))),
            Some(filter("active", "wb_filter_active", Some(active))),
            Some(filter("mine", "wb_filter_mine", Some(mine))),
            Some(filter("closed", "wb_filter_closed", Some(closed))),
            Some(filter("all", "wb_filter_all", Some(cases.len() as i64))),
            status
                .can_write_cases
                .then(|| filter("trash", "wb_filter_trash", None)),
        ];
        Self {
            rows: cases
                .iter()
                .map(|case| Row::of(case, custom, viewer, &now))
                .collect(),
            figures: [
                figure("active", "wb_stat_active", active, "folder", "primary"),
                figure(
                    "urgent",
                    "wb_stat_urgent",
                    urgent,
                    "alert-triangle",
                    "danger",
                ),
                figure(
                    "review",
                    "wb_stat_review_due",
                    review_due,
                    "clock",
                    "warning",
                ),
                figure("closed", "wb_stat_closed", closed, "check", "success"),
            ],
            filters: filters.into_iter().flatten().collect(),
            tags: custom
                .tags
                .iter()
                .map(|tag| Tag {
                    id: tag.id.clone(),
                    label: tag.label.clone(),
                })
                .collect(),
            sorts: [
                ("recent", "wb_sort_recent"),
                ("severity", "wb_sort_severity"),
                ("review", "wb_sort_review"),
            ]
            .map(|(id, label)| Sort {
                id,
                label: text(label),
            }),
            asked: asked
                .filter(|asked| cases.iter().any(|case| case.id == *asked))
                .map(str::to_string),
        }
    }
}

/// A case of the bin, which the cell puts back or erases with two people.
#[derive(Serialize)]
pub struct Binned {
    id: String,
    title: String,
    /// Who put it there, and when.
    binned: String,
    erasing: Erasing,
    /// What the button of a second person says.
    approves: String,
}

/// Where the early erasing of a case stands for the member.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Erasing {
    /// Nobody asked, or too long ago.
    ToAsk,
    /// The member asked: someone else answers.
    Waiting,
    ToApprove,
}

pub fn binned_cases(cases: &[CaseHeader], viewer: &str, zone: &Tz) -> Vec<Binned> {
    let now = Utc::now();
    cases
        .iter()
        .map(|case| {
            let is_stale = case
                .purge_requested_at
                .is_some_and(|asked| now - asked >= ERASING_ASKED_FOR);
            let asked_by = case.purge_requested_by_id.as_deref();
            Binned {
                id: case.id.clone(),
                title: case.title.clone(),
                binned: text_with(
                    "wb_trashed_by",
                    &[
                        ("name", case.deleted_by_name.as_deref().unwrap_or("-")),
                        (
                            "date",
                            &case
                                .deleted_at
                                .map(|date| day(&date, zone))
                                .unwrap_or_default(),
                        ),
                    ],
                ),
                erasing: match asked_by {
                    None => Erasing::ToAsk,
                    Some(_) if is_stale => Erasing::ToAsk,
                    Some(by) if by == viewer => Erasing::Waiting,
                    Some(_) => Erasing::ToApprove,
                },
                approves: text_with(
                    "wb_purge_approve",
                    &[(
                        "name",
                        case.purge_requested_by_name.as_deref().unwrap_or("-"),
                    )],
                ),
            }
        })
        .collect()
}
