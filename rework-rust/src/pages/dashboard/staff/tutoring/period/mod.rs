//! `/tutoring/{id}`: one tutoring, as `TutoringPeriodView.svelte`. On top,
//! where it is and what comes next; in the middle, the objectives, the missions
//! and the logbook; aside, the decision, the reports and the presence.
mod followed;
mod page_parts;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Badge, Card, Choice, PATH,
    answer::{Candidates, Detail, PeriodAnswer, Role, Status},
    mentor_text, status_badge,
};
use dashboard_frame::visit::member_visit::Visit;
use followed::{absences, edit_form, logbook, missions, objectives, readiness, reports, voice};
use guild_tutoring::{self as tutoring, tutoring_sheet};
use page_parts::{AbsenceRow, EditForm, Logbook, Missions, Ready, ReportRow, Step};
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::menu_items::MenuItem,
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub struct PeriodView<'a> {
    /// `None` when the bot doesn't find it, or it isn't the member's.
    shown: Option<Shown<'a>>,
}

#[derive(Serialize)]
struct Shown<'a> {
    /// The page, which what is written is sent under.
    address: String,
    title: &'a str,
    description: String,
    head: Card<'a>,
    status: Badge,
    mentor: String,
    /// Coaches it while it goes on: reports, objectives, missions, decision.
    coaches: bool,
    is_ongoing: bool,
    /// The options of who manages it.
    menu: Vec<MenuItem>,
    objectives: Vec<Step<'a>>,
    /// Who manages may build the path when it is empty.
    programs: Option<String>,
    missions: Missions<'a>,
    logbook: Logbook<'a>,
    readiness: Vec<Ready>,
    conclusion: Option<&'a str>,
    reports_every: String,
    reports: Vec<ReportRow<'a>>,
    voice: Option<String>,
    absences: Vec<AbsenceRow<'a>>,
    objective_states: [Choice<'static>; 3],
    report_kinds: [Choice<'static>; 3],
    statuses: [Choice<'static>; 2],
    /// An administrator may close it before the minimum duration.
    may_force: bool,
    edit: Option<EditForm<'a>>,
}

/// The tutoring `id`; `None` when it isn't found, or isn't the member's.
pub(super) async fn read(visit: &Visit, id: &str) -> Option<PeriodAnswer> {
    let is_id = !id.is_empty()
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'));
    if !is_id {
        return None;
    }
    read_answer::<PeriodAnswer>(async {
        tutoring_sheet::read(
            visit.engine(),
            visit.member.clone(),
            path_with("period_id", id)?,
        )
        .await
    })
    .await
}

/// The tutoring `id`, with who it can be given to for who manages it.
pub async fn read_with_candidates(
    visit: &Visit,
    id: &str,
) -> Option<(PeriodAnswer, Option<Candidates>)> {
    let answer = read(visit, id).await?;
    let candidates = if answer.role == Role::Manager {
        read_answer::<Candidates>(tutoring::candidates::read(
            visit.engine(),
            visit.member.clone(),
        ))
        .await
    } else {
        None
    };
    Some((answer, candidates))
}

pub fn shown<'a>(
    visit: &Visit,
    read: Option<&'a (PeriodAnswer, Option<Candidates>)>,
    zone: &Tz,
) -> PeriodView<'a> {
    PeriodView {
        shown: read.map(|(PeriodAnswer { period, role }, candidates)| {
            shown_period(visit, period, *role, candidates.as_ref(), zone)
        }),
    }
}

fn shown_period<'a>(
    visit: &Visit,
    period: &'a Detail,
    role: Role,
    candidates: Option<&'a Candidates>,
    zone: &Tz,
) -> Shown<'a> {
    let guild = visit.guild_id();
    let summary = &period.summary;
    let is_manager = role == Role::Manager;
    let is_ongoing = summary.status == Status::Ongoing;
    let coaches = matches!(role, Role::Manager | Role::Mentor) && is_ongoing;
    let name = summary.apprentice.name();
    let address = format!("{}/{}", link_to(guild, PATH), summary.id);
    let menu = if is_manager {
        manager_menu(&address, name)
    } else {
        Vec::new()
    };
    let may_force = visit.member.access.can_manage_settings()
        && period
            .readiness
            .iter()
            .any(|check| check.key == "duration" && !check.ok);
    let edit = candidates.map(|candidates| edit_form(candidates, summary));
    Shown {
        address,
        description: match summary
            .target_grade
            .as_deref()
            .filter(|grade| !grade.is_empty())
        {
            Some(grade) => text_with("tu_detail_desc_grade", &[("grade", grade)]),
            None => text("tu_detail_desc"),
        },
        head: Card::of(visit, summary, zone, false),
        status: status_badge(summary.status),
        mentor: mentor_text(summary.mentor.as_ref()),
        coaches,
        is_ongoing,
        menu,
        objectives: objectives(period),
        programs: is_manager.then(|| link_to(guild, &format!("{PATH}/programs"))),
        missions: missions(period, role, guild),
        logbook: logbook(period, role, is_ongoing, zone),
        readiness: readiness(period),
        conclusion: (!is_ongoing).then(|| summary.notes.as_deref().unwrap_or_default()),
        reports_every: text_with(
            "tu_reports_every",
            &[("days", &period.config.report_interval_days.to_string())],
        ),
        reports: reports(period, zone),
        voice: voice(period),
        absences: absences(period, zone),
        objective_states: [
            Choice::of("UNCHECKED", text("tu_obj_todo")),
            Choice::of("KNOWN", text("tu_obj_seen")),
            Choice::of("ACQUIRED", text("tu_obj_acquired")),
        ],
        report_kinds: [
            Choice::of("POSITIVE", text("tu_report_positive")),
            Choice::of("NEUTRAL", text("tu_report_neutral")),
            Choice::of("NEGATIVE", text("tu_report_negative")),
        ],
        statuses: [
            Choice::of("PASSED", text("tu_decision_pass")),
            Choice::of("FAILED", text("tu_decision_fail")),
        ],
        may_force,
        edit,
        title: name,
    }
}

fn manager_menu(address: &str, name: &str) -> Vec<MenuItem> {
    vec![
        MenuItem {
            label: text("tu_edit"),
            icon: "pencil",
            opens: "tu-edit",
            ..MenuItem::default()
        },
        MenuItem {
            label: text("common_delete"),
            icon: "trash",
            sends: format!("{address}/delete"),
            form: "tu-changes",
            confirms: format!(
                "{}\n\n{}",
                text_with("tu_delete_title", &[("name", name)]),
                text("tu_delete_desc")
            ),
            tone: "danger",
            ..MenuItem::default()
        },
    ]
}
