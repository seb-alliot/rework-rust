//! A case opened: what it is, where it stands, and what the cell may change of
//! it. Read one case at a time, since the bot writes down who opened what.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    case_content::{self, Content, Held},
    case_list::{Row, Tag, tags_of},
    labels,
};
use crate::saved::{Customization, NetworkPool, OpenedCase, Stage, Status, TeamMember};
use pages_core::dashboard::shared::{
    forms::{form_choices, menu_items::MenuItem},
    page::{member_visit::Visit, page_links::link_to},
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{day, text, text_with},
};

/// A closed case is erased after this long, and the cell is told this long
/// before, as the bot counts them.
const KEPT_ONCE_CLOSED: chrono::Duration = chrono::Duration::days(365);
const ERASED_SOON: chrono::Duration = chrono::Duration::days(7);

/// As `wb_case_file` of `components/wellbeing/case_file.html` takes it.
#[derive(Serialize)]
pub struct CaseFile {
    id: String,
    /// Where what is written about it goes.
    here: String,
    /// The timezone of the server, for the dates of the printed copy.
    zone: &'static str,
    title: String,
    status: Pill,
    severity: Pill,
    /// Why it was closed.
    closed_for: Option<String>,
    subject: String,
    category: String,
    created: String,
    is_report: bool,
    /// Whether its history is whole: `ok`, `partial` or `broken`.
    integrity: Option<String>,
    may_write: bool,
    /// The cell has addresses to send to the member the case is about.
    sends_resources: bool,
    /// What else the cell does with it; empty for who only reads.
    menu: Vec<MenuItem>,
    /// All the cell's tags for who writes, the ones put on it otherwise.
    tags: Vec<PickedTag>,
    erased: Option<Erased>,
    statuses: Vec<Pill>,
    severities: Vec<Pill>,
    /// The cell's steps, when the case may be put in one.
    stages: Vec<PickedStage>,
    absence: Option<Away>,
    summary: String,
    /// What heads its printed copy: who, what and since when.
    printed_under: String,
    content: Content,
}

/// A status or a severity, as a badge or as a choice.
#[derive(Serialize)]
struct Pill {
    code: String,
    label: String,
    tone: &'static str,
    is_picked: bool,
}

#[derive(Serialize)]
struct PickedTag {
    #[serde(flatten)]
    tag: Tag,
    is_picked: bool,
}

#[derive(Serialize)]
struct PickedStage {
    id: String,
    label: String,
    is_picked: bool,
}

/// When a closed case is erased.
#[derive(Serialize)]
struct Erased {
    title: String,
    is_soon: bool,
}

/// Who follows the case is away.
#[derive(Serialize)]
struct Away {
    title: String,
    /// Who is reminded in their place.
    backup: Option<ShownMember>,
}

/// What the page knows around the case it opens.
pub struct Around<'a> {
    pub status: &'a Status,
    pub custom: &'a Customization,
    pub files: &'a MemberFiles<'a>,
    pub zone: &'a Tz,
    pub has_resources: bool,
    pub viewer: &'a str,
    /// The cell, for who writes in the cases.
    pub team: &'a [TeamMember],
    pub pool: Option<&'a NetworkPool>,
}

impl CaseFile {
    pub async fn of(visit: &Visit, opened: &OpenedCase, around: &Around<'_>) -> Self {
        let case = &opened.item.header;
        let Around {
            status,
            custom,
            files,
            zone,
            has_resources,
            viewer,
            team,
            pool,
        } = around;
        let may_write = status.can_write_cases;
        let now = Utc::now();
        let pill = |code: &str, label: String, tone, picked: &str| Pill {
            code: code.to_string(),
            label,
            tone,
            is_picked: code == picked,
        };
        let status_pill = |code: &str| {
            pill(
                code,
                labels::status(code),
                labels::status_tone(code),
                &case.status,
            )
        };
        let severity_pill = |code: &str| {
            pill(
                code,
                labels::severity(code),
                labels::severity_tone(code),
                &case.severity,
            )
        };
        let put = tags_of(custom, &case.tag_ids);
        let backup = opened
            .assignee_absence
            .as_ref()
            .and_then(|absence| absence.backup_user_id.as_deref());
        let mentioned: Vec<&str> = case_content::mentioned(&opened.item)
            .into_iter()
            .chain(backup)
            .collect();
        let named = form_choices::members(visit, &mentioned).await;
        let held = Held {
            custom,
            files,
            zone,
            may_write,
            viewer,
            team,
            pool: *pool,
            named: &named,
        };
        let category = labels::category(custom, &case.category);
        let created = day(&case.created_at, zone);
        let here = link_to(visit.guild_id(), "/wellbeing");
        let here = format!("{here}/cases/{}", urlencoding::encode(&case.id));
        Self {
            id: case.id.clone(),
            title: case.title.clone(),
            status: status_pill(&case.status),
            severity: severity_pill(&case.severity),
            closed_for: opened
                .item
                .closed_reason
                .as_deref()
                .filter(|_| case.is_closed())
                .map(labels::close_reason),
            subject: case.subject_name.clone(),
            printed_under: [
                case.subject_name.as_str(),
                &category,
                &labels::status(&case.status),
                &labels::severity(&case.severity),
                &created,
            ]
            .join(" · "),
            category,
            created,
            is_report: case.source == "DISCORD",
            integrity: opened.integrity.clone(),
            may_write,
            sends_resources: may_write && *has_resources && case.subject_user_id.is_some(),
            menu: if may_write {
                menu(case.subject_user_id.as_deref(), files, &here)
            } else {
                Vec::new()
            },
            tags: if may_write {
                custom
                    .tags
                    .iter()
                    .map(|tag| PickedTag {
                        is_picked: case.tag_ids.contains(&tag.id),
                        tag: Tag {
                            id: tag.id.clone(),
                            label: tag.label.clone(),
                        },
                    })
                    .collect()
            } else {
                put.into_iter()
                    .map(|tag| PickedTag {
                        tag,
                        is_picked: true,
                    })
                    .collect()
            },
            erased: case.is_closed().then(|| {
                let date = case.updated_at + KEPT_ONCE_CLOSED;
                Erased {
                    title: text_with("wb_purge_date", &[("date", &day(&date, zone))]),
                    is_soon: date - now <= ERASED_SOON,
                }
            }),
            statuses: labels::STATUSES.into_iter().map(status_pill).collect(),
            severities: labels::SEVERITIES.into_iter().map(severity_pill).collect(),
            stages: if may_write && !case.is_closed() {
                stages(&status.board_columns, case.stage.as_deref())
            } else {
                Vec::new()
            },
            absence: opened.assignee_absence.as_ref().map(|absence| Away {
                title: match absence.until {
                    Some(until) => text_with("wb_absent_until", &[("date", &day(&until, zone))]),
                    None => text("wb_absent_open"),
                },
                backup: backup.map(|id| held.show(id)),
            }),
            summary: opened.item.summary.clone(),
            content: Content::of(&opened.item, &held),
            zone: zone.name(),
            here,
        }
    }
}

/// The file of the member the case is about, for who may open it, a copy to
/// print, and the bin.
fn menu(subject: Option<&str>, files: &MemberFiles<'_>, here: &str) -> Vec<MenuItem> {
    let member = subject
        .and_then(|id| files.show(id, None, None).file)
        .map(|href| MenuItem {
            label: text("wb_open_member"),
            description: text("wb_open_member_desc"),
            icon: "user",
            href,
            ..MenuItem::default()
        });
    let print = MenuItem {
        label: text("wb_export"),
        description: text("wb_export_desc"),
        icon: "printer",
        step: "print",
        ..MenuItem::default()
    };
    let delete = MenuItem {
        label: text("wb_delete_case"),
        description: text("wb_delete_case_warn"),
        icon: "trash",
        sends: format!("{here}/delete"),
        form: "wb-case-deeds",
        confirms: format!(
            "{}\n{}",
            text("wb_delete_case_q"),
            text("wb_delete_case_warn")
        ),
        tone: "danger",
        ..MenuItem::default()
    };
    member.into_iter().chain([print, delete]).collect()
}

fn stages(stages: &[Stage], put_in: Option<&str>) -> Vec<PickedStage> {
    stages
        .iter()
        .map(|stage| PickedStage {
            id: stage.id.clone(),
            label: stage.label.clone(),
            is_picked: put_in == Some(stage.id.as_str()),
        })
        .collect()
}

/// The line of the list for the case just read, which may have changed since
/// the list was.
pub fn case_row(opened: &OpenedCase, custom: &Customization, viewer: &str) -> Row {
    Row::of(&opened.item.header, custom, viewer, &Utc::now())
}
