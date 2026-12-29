//! A quiz while it is run: the question it is at with its answers, the ranking of the
//! players and the questions still to come.
use runique::prelude::*;

use super::answer::{Event, Given, Question, Stats};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use tools::writing::translated_texts::{text, text_with};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Draft,
    /// Published, its first question not asked yet.
    Ready,
    Running,
    Over,
}

/// Where a quiz is, read on its questions and never on the statistics, which may be late.
pub(super) struct Position<'a> {
    phase: Phase,
    /// The question asked, or the first to ask.
    current: Option<&'a Question>,
    /// Counted from 1; 0 while no question is asked.
    number: usize,
    /// On its last question: the next step ends it.
    pub(super) is_last: bool,
}

impl<'a> Position<'a> {
    pub(super) fn of(event: &'a Event) -> Self {
        let questions = &event.questions;
        let asked = questions.iter().position(Question::is_asked);
        let phase = match asked {
            _ if event.is_over() => Phase::Over,
            _ if event.status == "DRAFT" => Phase::Draft,
            Some(_) => Phase::Running,
            None => Phase::Ready,
        };
        let asked = asked.filter(|_| phase == Phase::Running);
        Self {
            phase,
            current: match phase {
                Phase::Ready => questions.iter().find(|question| question.is_waiting()),
                _ => asked.map(|place| &questions[place]),
            },
            number: asked.map_or(0, |place| place + 1),
            is_last: asked.is_some_and(|place| place + 1 == questions.len()),
        }
    }
}

/// As `quiz_control` of `components/events/quiz_control.html` takes it.
#[derive(Serialize)]
pub(super) struct QuizControl {
    is_draft: bool,
    is_over: bool,
    is_running: bool,
    progress: String,
    /// How many answered; `None` while no question is asked.
    answered: Option<String>,
    question: Option<Shown>,
    steps: Option<Steps>,
    ranking_title: String,
    ranking: Vec<Ranked>,
    rundown: Vec<Planned>,
}

#[derive(Serialize)]
struct Shown {
    text: String,
    image_url: Option<String>,
    options: Vec<Choice>,
}

#[derive(Serialize)]
struct Choice {
    letter: char,
    label: String,
    is_right: bool,
    percent: usize,
    count: String,
}

/// Moving a quiz from a question to another.
#[derive(Serialize)]
struct Steps {
    is_first: bool,
    next: String,
    icon: &'static str,
}

#[derive(Serialize)]
struct Ranked {
    rank: usize,
    member: ShownMember,
    /// The letter they answered with, and how it shows: `right`, `wrong` or `waiting`.
    answer: String,
    tone: &'static str,
    score: String,
}

#[derive(Serialize)]
struct Planned {
    number: usize,
    text: String,
    is_over: bool,
    is_asked: bool,
}

/// The letter an option goes by: A for the first.
fn letter(place: usize) -> char {
    ('A'..='Z').nth(place).unwrap_or('?')
}

/// `part` of `whole`, in percent.
fn percent(part: usize, whole: usize) -> usize {
    (part * 200 + whole).checked_div(whole * 2).unwrap_or(0)
}

impl Shown {
    fn of(question: &Question, given: &[Given]) -> Self {
        let right = question
            .correct_option_index
            .and_then(|index| usize::try_from(index).ok());
        let options = question.options().enumerate().map(|(place, label)| {
            let index = i64::try_from(place).ok();
            let chosen = given
                .iter()
                .filter(|answer| Some(answer.option_index) == index);
            let count = chosen.count();
            let percent = percent(count, given.len());
            Choice {
                letter: letter(place),
                label: label.to_string(),
                is_right: right == Some(place),
                percent,
                count: format!("{count} ({percent} %)"),
            }
        });
        Self {
            text: question.text.clone(),
            image_url: question.image_url.clone().filter(|url| !url.is_empty()),
            options: options.collect(),
        }
    }
}

impl Steps {
    fn of(at: &Position) -> Option<Self> {
        let (next, icon) = match at.phase {
            Phase::Ready => ("evq_start", "play"),
            Phase::Running if at.is_last => ("evc_btn_finish_quiz", "flag"),
            Phase::Running => ("evc_btn_next_question", "skip-forward"),
            Phase::Draft | Phase::Over => return None,
        };
        Some(Self {
            is_first: at.number <= 1,
            next: text(next),
            icon,
        })
    }
}

fn ranking(event: &Event, given: &[Given], files: &MemberFiles) -> Vec<Ranked> {
    let answers: HashMap<&str, &Given> = given
        .iter()
        .map(|answer| (answer.user_id.as_str(), answer))
        .collect();
    let players = event.participants.iter().zip(1..);
    let players = players.map(|(player, rank)| {
        let (answer, tone) = match answers.get(player.user_id.as_str()) {
            None => (text("evq_waiting"), "waiting"),
            Some(answer) => {
                let place = usize::try_from(answer.option_index).unwrap_or(usize::MAX);
                let tone = if answer.is_correct { "right" } else { "wrong" };
                (letter(place).to_string(), tone)
            }
        };
        Ranked {
            rank,
            member: files.show(&player.user_id, player.name(), player.avatar()),
            answer,
            tone,
            score: text_with("evc_score_points", &[("count", &player.score.to_string())]),
        }
    });
    players.collect()
}

impl QuizControl {
    pub(super) fn of(
        event: &Event,
        at: &Position,
        stats: Option<&Stats>,
        files: &MemberFiles,
    ) -> Self {
        let is_running = at.phase == Phase::Running;
        // The answers to another question aren't shown on this one.
        let given = stats
            .filter(|stats| {
                at.current
                    .is_some_and(|asked| stats.question_id.as_ref() == Some(&asked.id))
            })
            .map_or(&[][..], |stats| stats.responses.as_slice());
        let total = event.questions.len().to_string();
        let progress = match at.phase {
            Phase::Running => {
                let number = at.number.to_string();
                text_with(
                    "evc_progression_value",
                    &[("current", &number), ("total", &total)],
                )
            }
            Phase::Over => text("evq_finished"),
            Phase::Draft | Phase::Ready => text_with("evq_not_started", &[("count", &total)]),
        };
        let answered = given.len().to_string();
        let players = event.participants.len().to_string();
        Self {
            is_draft: at.phase == Phase::Draft,
            is_over: at.phase == Phase::Over,
            is_running,
            progress,
            answered: is_running.then(|| text_with("evq_answers_count", &[("count", &answered)])),
            question: at.current.map(|question| Shown::of(question, given)),
            steps: Steps::of(at),
            ranking_title: text_with("evq_ranking", &[("count", &players)]),
            ranking: ranking(event, given, files),
            rundown: event
                .questions
                .iter()
                .zip(1..)
                .map(|(question, number)| Planned {
                    number,
                    text: question.text.clone(),
                    is_over: question.is_over(),
                    is_asked: question.is_asked(),
                })
                .collect(),
        }
    }
}
