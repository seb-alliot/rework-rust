//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    TEXTS, Who,
    bot_answers::{Answer, Question},
};
use crate::server::events::{Header, Notice, notice_of, state_of};
use base_bot::relay::Refusal;
use base_web::custom_domain::dashboard_url;
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text, text_with},
};

/// What `pages/public_server/event_quiz.html` shows.
#[derive(Serialize)]
pub(super) struct QuizPage {
    server_id: String,
    title: String,
    is_presentation: bool,
    notice: Option<Notice>,
    shown: Option<Shown>,
    pub(super) text: &'static Texts,
}

#[derive(Serialize)]
struct Shown {
    header: Header,
    counter: Option<String>,
    is_over: bool,
    /// Where to sign in, for who has to before answering.
    sign_in: Option<String>,
    playing_as: Option<String>,
    /// Where the answers to the question go.
    answers: String,
    question: Option<Asked>,
    previous: Option<Right>,
    ranking: String,
    /// `None` before the first points, except on a big screen or at the end.
    leaders: Option<Vec<Ranked>>,
    /// The players' page, on a big screen.
    join: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Asked {
    pub(super) text: String,
    pub(super) image: Option<String>,
    pub(super) options: Vec<Choice>,
    pub(super) is_answered: bool,
}

#[derive(Serialize)]
pub(super) struct Choice {
    pub(super) letter: String,
    pub(super) text: String,
    pub(super) is_picked: bool,
}

#[derive(Serialize)]
struct Right {
    asked: String,
    answer: String,
}

#[derive(Serialize)]
struct Ranked {
    name: String,
    points: String,
}

impl QuizPage {
    pub(super) fn of(
        server_id: String,
        event_id: &str,
        answer: Result<Answer, Refusal>,
        who: Who,
    ) -> Self {
        let is_presentation = matches!(who, Who::Screen);
        let (title, notice, shown) = match answer {
            Ok(answer) => {
                let named = [
                    ("title", answer.event.title.as_str()),
                    ("guild", answer.guild_name.as_str()),
                ];
                let title = text_with("qz_page_title", &named);
                let shown = Shown::of(answer, &server_id, event_id, who);
                (title, None, Some(shown))
            }
            Err(refusal) => {
                let lost = ("qz_missing_title", "qz_missing_desc");
                let failed = ("qz_error_title", "qz_error_desc");
                let notice = notice_of(&refusal, "help-circle", lost, failed);
                (text("qz_fallback_title"), Some(notice), None)
            }
        };
        Self {
            server_id,
            title,
            is_presentation,
            notice,
            shown,
            text: kept_texts(TEXTS),
        }
    }
}

/// `A` to `J`, then their number.
pub(super) fn letter(place: usize) -> String {
    match u8::try_from(place) {
        Ok(place @ 0..10) => char::from(b'A' + place).to_string(),
        _ => (place + 1).to_string(),
    }
}

impl Shown {
    pub(super) fn of(answer: Answer, guild_id: &str, event_id: &str, who: Who) -> Self {
        let state = state_of(&answer.event.status);
        let is_over = state == "over";
        let path = format!("/{guild_id}/quiz/{event_id}");
        let is_screen = matches!(who, Who::Screen);
        let (sign_in, playing_as) = match who {
            Who::Player(Some(name)) if !is_over => {
                (None, Some(text_with("qz_playing_as", &[("name", &name)])))
            }
            Who::Player(None) if !is_over => {
                let sign_in = format!("/api/auth/discord/login?returnTo={path}");
                (Some(sign_in), None)
            }
            _ => (None, None),
        };
        let counter = answer.current.as_ref().map(|current| {
            text_with(
                "qz_question_counter",
                &[
                    ("number", &current.number.to_string()),
                    ("total", &answer.total_questions.to_string()),
                ],
            )
        });
        let leaders: Vec<_> = answer
            .leaderboard
            .into_iter()
            .map(|leader| Ranked {
                name: leader.name.unwrap_or_default(),
                points: text_with("qz_points", &[("count", &leader.score.to_string())]),
            })
            .collect();
        Self {
            counter,
            is_over,
            sign_in,
            playing_as,
            answers: answer
                .current
                .as_ref()
                .map(|current| format!("{path}/{}/answer", current.id))
                .unwrap_or_default(),
            question: answer.current.map(Question::asked),
            previous: answer.previous.and_then(|previous| {
                Some(Right {
                    asked: text_with("qz_previous_answer", &[("question", &previous.text)]),
                    answer: previous.answer.filter(|answer| !answer.is_empty())?,
                })
            }),
            ranking: text(if is_over {
                "qz_final_ranking"
            } else {
                "qz_ranking"
            }),
            leaders: (is_screen || is_over || !leaders.is_empty()).then_some(leaders),
            join: (is_screen && !is_over).then(|| format!("{}{path}", dashboard_url())),
            header: Header {
                server: answer.guild_name,
                server_icon: answer.guild_icon,
                title: answer.event.title,
                state,
            },
        }
    }
}
