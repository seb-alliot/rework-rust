//! `/dashboard/{guild_id}/tutoring`: the tutorings of the staff, as
//! `Tutoring.svelte` shows them: the home, `/tutoring/programs` for the path and
//! the rhythm, and `/tutoring/{id}` for one tutoring.
mod answer;
mod home;
mod period;
mod programs;
mod texts;
mod writes;

use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use self::{
    answer::{Person, Progress, Status, Summary},
    home::Home,
    period::PeriodView,
    programs::Programs,
};
use crate::common::response::Failure;
use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
    staff::planning::clock::short_day,
};

pub use writes::{
    add_log, add_mission, add_report, change_details, change_rhythm, create, decide,
    note_objective, open_missions, remove, remove_objective, save_objective,
};

const TEMPLATE: &str = "pages/dashboard/staff/tutoring.html";
/// What the buttons and the forms change, for htmx.
const PART: &str = "pages/dashboard/staff/_tutoring_content.html";
/// What the templates call the page.
const NAME: &str = "tutoring";
const PATH: &str = "/tutoring";
const MODULE: &str = "tutoring";
/// The view of the path and the rhythm; the others are named by a tutoring.
const PROGRAMS: &str = "programs";

/// What the address asks of the view: the modal it opens with.
#[derive(Default, Deserialize)]
pub struct Asked {
    /// `programs`: the objective edited, `new` for a new one.
    item: Option<String>,
    /// `programs`: the step of the new objective.
    step: Option<String>,
}

/// What `pages/dashboard/staff/_tutoring_content.html` shows.
#[derive(Serialize)]
struct TutoringPage {
    is_off: bool,
    modules: String,
    /// `home`, `programs` or `period`.
    view: &'static str,
    /// One of them, the view's; `None` when the bot doesn't answer.
    home: Option<Home>,
    programs: Option<Programs>,
    period: Option<PeriodView>,
    /// The home, where « back » leads.
    back: String,
    text: Texts,
}

pub async fn tutoring(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let view = request.get_path("view").unwrap_or_default().to_string();
    show(&engine, &visit, request, &view, &asked).await
}

/// The view called `name`, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((shell, page)) = load(engine, visit, name, asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(if is_from_htmx(&request.headers) {
        render_page(request, PART, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    name: &str,
    asked: &Asked,
) -> Result<Option<(Shell, TutoringPage)>, Failure> {
    let (shell, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let zone = zone?;
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let view = match name {
        "" => "home",
        PROGRAMS => "programs",
        _ => "period",
    };
    let mut page = TutoringPage {
        is_off,
        modules: link_to(id, "/modules"),
        view,
        home: None,
        programs: None,
        period: None,
        back: link_to(id, PATH),
        text: texts(texts::TEXTS),
    };
    if !is_off {
        match view {
            "home" => page.home = home::load(visit, &zone).await,
            "programs" => page.programs = programs::load(visit, asked).await,
            _ => page.period = period::load(visit, name, &zone).await,
        }
    }
    Ok(Some((shell, page)))
}

/// A tutoring at a glance, as `TutoringCard.svelte`.
#[derive(Serialize)]
pub struct Card {
    href: String,
    name: String,
    avatar_url: Option<String>,
    initial: String,
    /// The grade aimed at, and the tutor.
    about: String,
    /// `None` while it goes on.
    status: Option<Badge>,
    objectives: String,
    /// The day it is at, or when it ended.
    when: String,
    percent: i64,
    next: String,
    is_overdue: bool,
    is_ongoing: bool,
    /// What the search reads.
    words: String,
}

#[derive(Serialize)]
pub struct Badge {
    label: String,
    tone: &'static str,
}

impl Card {
    fn of(visit: &Visit, summary: &Summary, zone: &Tz, shows_mentor: bool) -> Self {
        let name = summary.apprentice.name();
        let target = summary
            .target_grade
            .as_deref()
            .filter(|grade| !grade.is_empty());
        let mut about = match target {
            Some(grade) => text_with("tu_card_target", &[("grade", grade)]),
            None => text("tu_card_no_target"),
        };
        if shows_mentor {
            about = format!("{about} · {}", mentor_text(summary.mentor.as_ref()));
        }
        let words = [
            name.clone(),
            summary
                .mentor
                .as_ref()
                .map(Person::name)
                .unwrap_or_default(),
            target.unwrap_or_default().to_string(),
        ]
        .join(" ")
        .to_lowercase();
        Self {
            href: format!("{}/{}", link_to(visit.guild_id(), PATH), summary.id),
            initial: initial(&name),
            avatar_url: summary.apprentice.avatar_url.clone(),
            name,
            about,
            status: (summary.status != Status::Ongoing).then(|| status_badge(summary.status)),
            objectives: objectives_text(summary),
            when: when_text(summary, zone),
            percent: percent(summary),
            next: next_report(summary),
            is_overdue: summary.report_overdue,
            is_ongoing: summary.status == Status::Ongoing,
            words,
        }
    }
}

fn mentor_text(mentor: Option<&Person>) -> String {
    mentor.map_or_else(
        || text("tu_no_mentor"),
        |mentor| text_with("tu_card_mentor", &[("name", &mentor.name())]),
    )
}

fn status_badge(status: Status) -> Badge {
    let (label, tone) = match status {
        Status::Ongoing => ("tu_status_ongoing", "primary"),
        Status::Passed => ("tu_status_passed", "success"),
        Status::Failed => ("tu_status_failed", "danger"),
    };
    Badge {
        label: text(label),
        tone,
    }
}

fn objectives_text(summary: &Summary) -> String {
    text_with(
        "tu_card_objectives",
        &[
            ("acquired", &summary.progress.acquired.to_string()),
            ("total", &summary.progress.total.to_string()),
        ],
    )
}

fn when_text(summary: &Summary, zone: &Tz) -> String {
    if summary.status == Status::Ongoing {
        return text_with(
            "tu_card_day",
            &[
                ("day", &summary.days_elapsed.to_string()),
                ("planned", &summary.planned_duration_days.to_string()),
            ],
        );
    }
    summary.end_date.as_ref().map_or_else(String::new, |end| {
        text_with("tu_card_ended", &[("date", &day_of(end, zone))])
    })
}

/// `21 déc.`, as `formatDay`.
fn day_of(at: &DateTime<Utc>, zone: &Tz) -> String {
    short_day(at.with_timezone(zone).date_naive())
}

/// The objectives acquired, from 0 to 100.
fn percent(summary: &Summary) -> i64 {
    let Progress { total, acquired } = summary.progress;
    if total == 0 {
        0
    } else {
        (acquired as f64 / total as f64 * 100.0).round() as i64
    }
}

/// Where the next report is, in a sentence: `nextReportText`.
fn next_report(summary: &Summary) -> String {
    if summary.status != Status::Ongoing {
        return String::new();
    }
    if summary.mentor.is_none() {
        return text("tu_no_mentor");
    }
    let Some(next) = summary.next_report_at else {
        return String::new();
    };
    let seconds = (next - Utc::now()).num_seconds() as f64;
    let days = (seconds / 86_400.0).ceil() as i64;
    if summary.report_overdue {
        text_with("tu_report_overdue", &[("days", &days.abs().to_string())])
    } else if days <= 0 {
        text("tu_report_today")
    } else {
        text_with("tu_report_in", &[("days", &days.to_string())])
    }
}

fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map_or_else(|| "?".to_string(), |first| first.to_uppercase().collect())
}

/// A choice of a select: `value` and `label`.
#[derive(Serialize)]
pub struct Choice {
    value: String,
    label: String,
}

impl Choice {
    fn of(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// The hierarchies, then the grades with the hierarchy they belong to, which
/// `dependent_fields.js` hides when another one is picked.
#[derive(Serialize)]
pub struct Targets {
    hierarchies: Vec<Choice>,
    grades: Vec<GradeChoice>,
}

#[derive(Serialize)]
pub struct GradeChoice {
    name: String,
    /// Empty when it is in every hierarchy.
    hierarchy: String,
}

impl Targets {
    fn of(candidates: &answer::Candidates) -> Self {
        Self {
            hierarchies: candidates
                .hierarchies
                .iter()
                .map(|each| Choice::of(&each.id, &each.name))
                .collect(),
            grades: candidates
                .grades
                .iter()
                .map(|grade| GradeChoice {
                    name: grade.name.clone(),
                    hierarchy: grade.hierarchy_id.clone().unwrap_or_default(),
                })
                .collect(),
        }
    }
}
