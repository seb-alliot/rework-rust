//! The event as it is followed: its figures, its steps, its people.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answer::{self, Event, Registration, RegistrationsAnswer, Stats, StatsAnswer},
    live_results::{Results, Shown},
    page_content::{kind_of, read_tournament, status},
    quiz::{Position, QuizControl},
    registrations::{Asked as AskedOfRegistrations, Registrations},
    tournament_panel::Panel,
};
use dashboard_frame::{people::shown_members::MemberFiles, visit::member_visit::Visit};
use guild_events::{self as events, formulaires::SeedSwap};
use tools::{
    answers::route_answers::{path_with, read_answer},
    figures::tiles::Stat,
    writing::translated_texts::text,
};

#[derive(Serialize)]
pub(super) struct Followed {
    quiz_pages: Option<QuizPages>,
    /// What is asked before ending it; `None` once it is over, and on the last question
    /// of a quiz, whose next step ends it.
    ending: Option<String>,
    /// What the members do on Discord isn't told to the page: it reads itself again often.
    is_read_often: bool,
    quiz: Option<QuizControl>,
    measures: Vec<Stat>,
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

/// What the bot tells of an event beside itself, by its kind.
pub(super) struct Known {
    stats: Option<Stats>,
    registrations: Vec<Registration>,
    tournament: Option<answer::Tournament>,
}

impl Known {
    pub(super) async fn ask(visit: &Visit, event: &Event, event_id: &str) -> Self {
        let with_registrations = event.has_registrations();
        let stats = async {
            if with_registrations || event.is_seasonal() {
                return None;
            }
            let answer: Option<StatsAnswer> = read_answer(async {
                let path = path_with("event_id", event_id)?;
                events::statistics::read(visit.engine(), visit.member.clone(), path).await
            })
            .await;
            answer.and_then(|answer| answer.stats)
        };
        let registrations = async {
            if !with_registrations {
                return None;
            }
            let answer: Option<RegistrationsAnswer> = read_answer(async {
                let path = path_with("event_id", event_id)?;
                events::registrations::read(visit.engine(), visit.member.clone(), path).await
            })
            .await;
            answer.map(|answer| answer.registrations)
        };
        let tournament = async {
            if event.kind == "TOURNAMENT" {
                read_tournament(visit, event_id).await
            } else {
                None
            }
        };
        let (stats, registrations, tournament) = tokio::join!(stats, registrations, tournament);
        Self {
            stats,
            registrations: registrations.unwrap_or_default(),
            tournament,
        }
    }
}

/// Where the event is followed, and by whom.
pub(super) struct At<'a> {
    pub(super) guild_id: &'a str,
    pub(super) event_id: &'a str,
    /// The page's own address.
    pub(super) own: &'a str,
    pub(super) tab: Option<&'a str>,
    pub(super) files: &'a MemberFiles<'a>,
    pub(super) zone: &'a Tz,
}

impl Followed {
    pub(super) fn of(
        event: &Event,
        known: &Known,
        at: &At<'_>,
        swap: impl FnOnce() -> SeedSwap,
    ) -> Self {
        let (guild_id, event_id) = (at.guild_id, at.event_id);
        let is_tournament = event.kind == "TOURNAMENT";
        let is_quiz = event.kind == "QUIZ";
        let with_registrations = event.has_registrations();
        let stats = known.stats.as_ref();
        let position = is_quiz.then(|| Position::of(event));
        let is_ended_by_next = position.as_ref().is_some_and(|position| position.is_last);
        Self {
            quiz_pages: (is_quiz && event.status != "DRAFT").then(|| {
                let players = format!("/{guild_id}/quiz/{event_id}");
                QuizPages {
                    presentation: format!("{players}/presentation"),
                    players,
                }
            }),
            ending: (!event.is_over() && !is_ended_by_next).then(|| {
                let mut asked = vec![text("evc_confirm_finish_event")];
                if is_tournament {
                    asked.push(text("evc_finish_tournament_desc"));
                }
                asked.join("\n\n")
            }),
            is_read_often: !event.is_over(),
            quiz: position.map(|position| QuizControl::of(event, &position, stats, at.files)),
            measures: if is_quiz {
                Vec::new()
            } else {
                measures(event, known.registrations.len())
            },
            is_tournament,
            tournament: known.tournament.as_ref().map(|tournament| {
                let public = format!("/{guild_id}/tournaments/{event_id}");
                Panel::of(tournament, at.tab, at.own, swap(), public)
            }),
            registrations: with_registrations.then(|| {
                let asked = AskedOfRegistrations {
                    address: at.own,
                    is_tournament,
                    has_form: event.form_id.is_some(),
                    zone: at.zone,
                };
                Registrations::of(&known.registrations, &asked, at.files)
            }),
            results: (!with_registrations && !is_quiz).then(|| {
                let shown = Shown {
                    stats,
                    wants_players: at.tab == Some("participants"),
                    address: at.own,
                    zone: at.zone,
                    files: at.files,
                };
                Results::of(event, &shown)
            }),
        }
    }
}

/// The three figures above the page, by kind of event. A quiz has none.
fn measures(event: &Event, registered: usize) -> Vec<Stat> {
    let measure = |label: &str, value: String, icon, tone| Stat {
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
    } else {
        let challenges = event.ctf_challenges.len().to_string();
        shown.push(measure("evc_col_challenges", challenges, "flag", "success"));
        shown.push(players("tertiary"));
    }
    shown
}
