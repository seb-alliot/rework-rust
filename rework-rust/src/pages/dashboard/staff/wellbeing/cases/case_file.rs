//! A case opened: what it is, where it stands, and what the cell may change of
//! it. Read one case at a time, since the bot writes down who opened what.
use chrono_tz::Tz;
use runique::prelude::*;
use std::borrow::Cow;

use super::{
    case_content::{self, Content, Held},
    case_list::{Row, tags_of},
    labels,
};
use crate::saved::{Absence, CaseHeader, Customization, Named, OpenedCase, Stage};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use tools::{
    forms::menu_items::MenuItem,
    page::page_links::link_to,
    writing::translated_texts::{day, text, text_with},
};

/// A closed case is erased after this long, and the cell is told this long
/// before, as the bot counts them.
const KEPT_ONCE_CLOSED: chrono::Duration = chrono::Duration::days(365);
const ERASED_SOON: chrono::Duration = chrono::Duration::days(7);

/// As `wb_case_file` of `components/wellbeing/case_file.html` takes it.
#[derive(Serialize)]
pub struct CaseFile<'a> {
    id: &'a str,
    /// Where what is written about it goes.
    here: String,
    /// The timezone of the server, for the dates of the printed copy.
    zone: &'static str,
    title: &'a str,
    status: Pill<'a>,
    severity: Pill<'a>,
    /// Why it was closed.
    closed_for: Option<String>,
    subject: &'a str,
    category: Cow<'a, str>,
    created: String,
    is_report: bool,
    /// Whether its history is whole: `ok`, `partial` or `broken`.
    integrity: Option<&'a str>,
    may_write: bool,
    /// The cell has addresses to send to the member the case is about.
    sends_resources: bool,
    /// What else the cell does with it; empty for who only reads.
    menu: Vec<MenuItem>,
    /// All the cell's tags for who writes, the ones put on it otherwise.
    tags: Vec<PickedTag<'a>>,
    erased: Option<Erased>,
    statuses: Vec<Pill<'a>>,
    severities: Vec<Pill<'a>>,
    /// The cell's steps, when the case may be put in one.
    stages: Vec<PickedStage<'a>>,
    absence: Option<Away>,
    summary: &'a str,
    /// What heads its printed copy: who, what and since when.
    printed_under: String,
    content: Content<'a>,
}

/// A status or a severity, as a badge or as a choice.
#[derive(Serialize)]
struct Pill<'a> {
    code: &'a str,
    label: String,
    tone: &'static str,
    is_picked: bool,
}

#[derive(Serialize)]
pub struct PickedTag<'a> {
    id: &'a str,
    label: &'a str,
    is_picked: bool,
}

/// All the cell's tags, those `put` picked.
pub fn picked_tags<'a>(custom: &'a Customization, put: &[String]) -> Vec<PickedTag<'a>> {
    let tags = custom.tags.iter();
    tags.map(|tag| picked_tag(tag, put.contains(&tag.id)))
        .collect()
}

fn picked_tag(tag: &Named, is_picked: bool) -> PickedTag<'_> {
    PickedTag {
        id: &tag.id,
        label: &tag.label,
        is_picked,
    }
}

#[derive(Serialize)]
struct PickedStage<'a> {
    id: &'a str,
    label: &'a str,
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

fn pill<'a>(code: &'a str, label: String, tone: &'static str, picked: &str) -> Pill<'a> {
    Pill {
        code,
        label,
        tone,
        is_picked: code == picked,
    }
}

fn status_pill<'a>(code: &'a str, case: &CaseHeader) -> Pill<'a> {
    let tone = labels::status_tone(code);
    pill(code, labels::status(code), tone, &case.status)
}

fn severity_pill<'a>(code: &'a str, case: &CaseHeader) -> Pill<'a> {
    let tone = labels::severity_tone(code);
    pill(code, labels::severity(code), tone, &case.severity)
}

/// The members the file names by their id: who follows the case, who it was given
/// to, who stands in for them.
pub fn mentioned(opened: &OpenedCase) -> Vec<&str> {
    let backup = opened.assignee_absence.as_ref().and_then(backup_of);
    case_content::mentioned(&opened.item)
        .chain(backup)
        .collect()
}

fn backup_of(absence: &Absence) -> Option<&str> {
    absence.backup_user_id.as_deref()
}

impl<'a> CaseFile<'a> {
    pub fn of(guild_id: &str, opened: &'a OpenedCase, held: &Held<'a>) -> Self {
        let case = &opened.item.header;
        let may_write = held.may_write();
        let category = labels::category(held.custom, &case.category);
        let created = day(&case.created_at, held.zone);
        let here = link_to(guild_id, "/wellbeing");
        let here = format!("{here}/cases/{}", urlencoding::encode(&case.id));
        let status = status_pill(&case.status, case);
        let severity = severity_pill(&case.severity, case);
        let statuses = labels::STATUSES.into_iter();
        let severities = labels::SEVERITIES.into_iter();
        let subject = case.subject_user_id.as_deref();
        Self {
            id: &case.id,
            title: &case.title,
            closed_for: opened
                .item
                .closed_reason
                .as_deref()
                .filter(|_| case.is_closed())
                .map(labels::close_reason),
            subject: &case.subject_name,
            printed_under: [
                case.subject_name.as_str(),
                &category,
                &status.label,
                &severity.label,
                &created,
            ]
            .join(" · "),
            status,
            severity,
            category,
            created,
            is_report: case.source == "DISCORD",
            integrity: opened.integrity.as_deref(),
            may_write,
            sends_resources: may_write && held.has_resources && subject.is_some(),
            menu: if may_write {
                menu(subject, held.files, &here)
            } else {
                Vec::new()
            },
            tags: if may_write {
                picked_tags(held.custom, &case.tag_ids)
            } else {
                let put = tags_of(held.custom, &case.tag_ids);
                put.map(|tag| picked_tag(tag, true)).collect()
            },
            erased: case.is_closed().then(|| erased(case, held.zone)),
            statuses: statuses.map(|code| status_pill(code, case)).collect(),
            severities: severities.map(|code| severity_pill(code, case)).collect(),
            stages: if may_write && !case.is_closed() {
                stages(&held.status.board_columns, case.stage.as_deref())
            } else {
                Vec::new()
            },
            absence: opened
                .assignee_absence
                .as_ref()
                .map(|absence| away(absence, held)),
            summary: &opened.item.summary,
            content: Content::of(&opened.item, held),
            zone: held.zone.name(),
            here,
        }
    }
}

fn erased(case: &CaseHeader, zone: &Tz) -> Erased {
    let date = case.updated_at + KEPT_ONCE_CLOSED;
    Erased {
        title: text_with("wb_purge_date", &[("date", &day(&date, zone))]),
        is_soon: date - Utc::now() <= ERASED_SOON,
    }
}

fn away(absence: &Absence, held: &Held<'_>) -> Away {
    Away {
        title: match absence.until {
            Some(until) => text_with("wb_absent_until", &[("date", &day(&until, held.zone))]),
            None => text("wb_absent_open"),
        },
        backup: backup_of(absence).map(|id| held.show(id)),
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

fn stages<'a>(stages: &'a [Stage], put_in: Option<&str>) -> Vec<PickedStage<'a>> {
    stages
        .iter()
        .map(|stage| PickedStage {
            id: &stage.id,
            label: &stage.label,
            is_picked: put_in == Some(stage.id.as_str()),
        })
        .collect()
}

/// The line of the list for the case just read, which may have changed since
/// the list was.
pub fn case_row<'a>(opened: &'a OpenedCase, held: &Held<'a>) -> Row<'a> {
    Row::of(&opened.item.header, held.custom, held.viewer, &Utc::now())
}
