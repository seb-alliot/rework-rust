//! `/dashboard/{guild_id}/events/control/{event_id}`: following an event while
//! it is played: the questions of a quiz moved forward, the challenges solved,
//! the registrations, and the tree of a tournament. The bot runs it.
pub(in crate::pages) mod answer;
mod live_results;
mod registrations;
mod texts;
pub(in crate::pages) mod tournament_board;
pub(in crate::pages) mod tournament_panel;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use crate::common::response::Failure;
use crate::guild::events;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        member_visit::Visit,
        page_links::link_to,
        shown_members::MemberFiles,
        translated_texts::{Texts, text, text_with, texts},
    },
};
use answer::{Answer, Event, Question, RegistrationsAnswer, Stats, StatsAnswer, TournamentAnswer};
use live_results::{Results, Shown};
use registrations::{Asked as AskedOfRegistrations, Registrations};
use tournament_panel::Panel;

const TEMPLATE: &str = "pages/dashboard/moderation/event_control.html";
/// Its place in the menu: the page of the events.
const PATH: &str = "/events";

#[derive(Deserialize)]
pub struct InPath {
    event_id: String,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    tab: Option<String>,
}

/// What `pages/dashboard/moderation/event_control.html` shows.
#[derive(Serialize)]
struct ControlPage {
    title: String,
    description: String,
    back: String,
    edit: String,
    /// `None` when the bot doesn't answer, or doesn't know the event.
    event: Option<Followed>,
    text: Texts,
}

/// The event as it is followed.
#[derive(Serialize)]
struct Followed {
    api: String,
    quiz_pages: Option<QuizPages>,
    steps: Option<Steps>,
    /// What is asked before ending it; `None` once it is over.
    ending: Option<String>,
    measures: Vec<Measure>,
    is_tournament: bool,
    /// `None` for a tournament the bot says nothing of.
    tournament: Option<Panel>,
    registrations: Option<Registrations>,
    results: Option<Results>,
}

/// The pages of a quiz anyone opens.
#[derive(Serialize)]
struct QuizPages {
    players: String,
    presentation: String,
}

/// Moving a quiz from a question to the next.
#[derive(Serialize)]
struct Steps {
    is_first: bool,
    next: String,
}

#[derive(Serialize)]
struct Measure {
    label: String,
    value: String,
    icon: &'static str,
    tone: &'static str,
}

fn kind_of(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "TOURNAMENT" => ("ev_type_tournament", "trophy"),
        "QUIZ" => ("ev_type_quiz", "help-circle"),
        "CTF" => ("ev_type_ctf", "flag"),
        "ADVENT" => ("ev_type_advent", "gift"),
        "EGG_HUNT" => ("ev_type_egg_hunt", "sparkles"),
        _ => ("ev_type_custom", "calendar"),
    }
}

fn status(status: &str) -> String {
    match status {
        "DRAFT" => text("ev_status_draft"),
        "PUBLISHED" => text("ev_status_published"),
        "ONGOING" => text("ev_status_ongoing"),
        "COMPLETED" => text("ev_status_completed"),
        "CANCELLED" => text("ev_status_cancelled"),
        other => other.to_string(),
    }
}

pub async fn event_control(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Ok(Path(InPath { event_id })) = in_path else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    // It becomes a part of an address.
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if event_id.is_empty() || !event_id.chars().all(is_plain) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let Query(Asked { tab }) = asked.unwrap_or_default();
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(async {
            events::reading::read_one(
                visit.engine(),
                visit.member.clone(),
                path_with("event_id", &event_id)?,
            )
            .await
        }),
        visit.timezone(&engine),
    );
    let (Some((shell, state)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let guild_id = visit.guild_id();
    let event = answer.and_then(|answer| answer.event);
    let label = event.as_ref().map(|event| text(kind_of(&event.kind).0));
    let own = link_to(guild_id, &format!("/events/control/{event_id}"));

    let followed = match &event {
        Some(event) => {
            let with_registrations = event.has_registrations();
            let is_tournament = event.kind == "TOURNAMENT";
            let stats = async {
                if with_registrations || event.is_seasonal() {
                    return None;
                }
                let answer: Option<StatsAnswer> = read_answer(async {
                    events::statistics::read(
                        visit.engine(),
                        visit.member.clone(),
                        path_with("event_id", &event_id)?,
                    )
                    .await
                })
                .await;
                answer.and_then(|answer| answer.stats)
            };
            let registrations = async {
                if !with_registrations {
                    return None;
                }
                let answer: Option<RegistrationsAnswer> = read_answer(async {
                    events::registrations::read(
                        visit.engine(),
                        visit.member.clone(),
                        path_with("event_id", &event_id)?,
                    )
                    .await
                })
                .await;
                answer.map(|answer| answer.registrations)
            };
            let tournament = async {
                if !is_tournament {
                    return None;
                }
                let answer: Option<TournamentAnswer> = read_answer(async {
                    events::tournament::read(
                        visit.engine(),
                        visit.member.clone(),
                        path_with("event_id", &event_id)?,
                    )
                    .await
                })
                .await;
                answer.and_then(|answer| answer.tournament)
            };
            let (stats, registrations, tournament) = tokio::join!(stats, registrations, tournament);

            let api = format!("/api/dashboard/guilds/{guild_id}/events/{event_id}");
            let files = MemberFiles::of(&visit, &state);
            let question = current_question(event, stats.as_ref());
            let registrations = registrations.unwrap_or_default();
            let is_quiz = event.kind == "QUIZ";
            // Counted from 1; 0 while no question was asked.
            let asked_so_far = stats
                .as_ref()
                .and_then(|stats| stats.question_id.as_ref())
                .and_then(|id| event.questions.iter().position(|one| &one.id == id))
                .map_or(0, |place| place + 1);
            let questions = event.questions.len();
            let public = format!("/{guild_id}/tournaments/{event_id}");

            Some(Followed {
                quiz_pages: (is_quiz && event.status != "DRAFT").then(|| {
                    let players = format!("/{guild_id}/quiz/{event_id}");
                    QuizPages {
                        presentation: format!("{players}/presentation"),
                        players,
                    }
                }),
                steps: (is_quiz && !event.is_over()).then(|| Steps {
                    is_first: asked_so_far <= 1,
                    next: text(if asked_so_far == questions {
                        "evc_btn_finish_quiz"
                    } else {
                        "evc_btn_next_question"
                    }),
                }),
                ending: (!event.is_over()).then(|| {
                    let mut asked = vec![text("evc_confirm_finish_event")];
                    if is_tournament {
                        asked.push(text("evc_finish_tournament_desc"));
                    }
                    asked.join("\n\n")
                }),
                measures: measures(event, registrations.len(), asked_so_far),
                is_tournament,
                tournament: tournament
                    .as_ref()
                    .map(|tournament| Panel::of(tournament, tab.as_deref(), &own, &api, public)),
                registrations: with_registrations.then(|| {
                    let asked = AskedOfRegistrations {
                        api: &api,
                        is_tournament,
                        has_form: event.form_id.is_some(),
                        zone: &zone,
                    };
                    Registrations::of(&registrations, &asked, &files)
                }),
                results: (!with_registrations).then(|| {
                    let shown = Shown {
                        stats: stats.as_ref(),
                        question,
                        wants_players: tab.as_deref() == Some("participants"),
                        address: &own,
                        zone: &zone,
                        files: &files,
                    };
                    Results::of(event, &shown)
                }),
                api,
            })
        }
        None => None,
    };

    let page = ControlPage {
        title: event
            .as_ref()
            .map_or_else(|| text("evc_pilot_title"), |event| event.title.clone()),
        description: label
            .map(|label| text_with("evc_page_desc", &[("type", &label)]))
            .unwrap_or_default(),
        back: link_to(guild_id, PATH),
        edit: link_to(guild_id, &format!("/events/edit/{event_id}")),
        event: followed,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "control", &page).await)
}

/// The question the statistics are about, else the last of the quiz.
fn current_question<'a>(event: &'a Event, stats: Option<&Stats>) -> Option<&'a Question> {
    let asked = stats.and_then(|stats| stats.question_id.as_ref());
    event
        .questions
        .iter()
        .find(|question| Some(&question.id) == asked)
        .or(event.questions.last())
}

/// The three figures above the page, by kind of event.
fn measures(event: &Event, registered: usize, asked_so_far: usize) -> Vec<Measure> {
    let measure = |label: &str, value: String, icon, tone| Measure {
        label: text(label),
        value,
        icon,
        tone,
    };
    let people = event.participants.len().to_string();
    let players = |tone| measure("evc_participants_count", people.clone(), "users", tone);
    let icon = kind_of(&event.kind).1;
    let mut shown = vec![measure("evc_col_status", status(&event.status), "zap", "")];
    if event.has_registrations() {
        let form = event
            .custom_form
            .as_ref()
            .and_then(|form| form.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| text("evc_direct_registration"));
        let places = event.most_entries();
        let count = if places > 0 {
            format!("{registered} / {places}")
        } else {
            registered.to_string()
        };
        shown.push(measure("evc_col_form", form, "file-text", "tertiary"));
        shown.push(measure("evc_registered_count", count, "users", "success"));
    } else if event.is_seasonal() {
        let total: i64 = event.participants.iter().map(|player| player.score).sum();
        let counted = if event.kind == "ADVENT" {
            "evc_total_opened"
        } else {
            "evc_total_found"
        };
        shown.push(players("tertiary"));
        shown.push(measure(counted, total.to_string(), icon, "success"));
    } else if event.kind == "CTF" {
        let challenges = event.ctf_challenges.len().to_string();
        shown.push(measure("evc_col_challenges", challenges, "flag", "success"));
        shown.push(players("tertiary"));
    } else {
        let progress = text_with(
            "evc_progression_value",
            &[
                ("current", &asked_so_far.max(1).to_string()),
                ("total", &event.questions.len().to_string()),
            ],
        );
        shown.push(measure(
            "evc_col_progression",
            progress,
            "help-circle",
            "primary",
        ));
        shown.push(players("tertiary"));
    }
    shown
}
