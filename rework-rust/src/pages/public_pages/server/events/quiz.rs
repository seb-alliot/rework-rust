//! `/{guild_id}/quiz/{event_id}`: a quiz on the web beside its message on
//! Discord, where the signed-in members answer as they do there; and
//! `…/presentation`, the same for a big screen, which takes no answer.
use runique::{
    axum::{extract::Request, http::HeaderMap},
    prelude::serde_json::json,
    prelude::*,
};

use super::{Header, Notice, notice_of, state_of};
use crate::{
    auth::signed_in::SignedIn,
    bot::relay::Refusal,
    common::request::VisitorIp,
    guild::events::public_quiz,
    pages::{
        dashboard::shared::{
            route_answers::{path_of, read_answer_or_why},
            translated_texts::{Texts, text, text_with, texts},
        },
        public_pages::{
            is_plain,
            server::{opened, rendered},
        },
    },
    settings::SETTINGS,
};

const TEMPLATE: &str = "pages/public_server/event_quiz.html";

const TEXTS: &[&str] = &[
    "common_retry",
    "ev_status_completed",
    "qz_answer_failed",
    "qz_answer_saved",
    "qz_join_hint",
    "qz_login_cta",
    "qz_login_desc",
    "qz_login_title",
    "qz_ranking_empty",
    "qz_waiting_desc",
    "qz_waiting_title",
    "tn_live",
    "tn_powered_by",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    event_id: String,
}

/// What `guild::events::public_quiz` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    guild_name: String,
    guild_icon: Option<String>,
    event: Event,
    total_questions: usize,
    current: Option<Question>,
    previous: Option<Previous>,
    leaderboard: Vec<Leader>,
}

#[derive(Deserialize)]
struct Event {
    title: String,
    status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Question {
    id: String,
    number: usize,
    text: String,
    options: Vec<String>,
    image_url: Option<String>,
    /// The place of the visitor's own.
    my_answer: Option<usize>,
}

/// The question before, with the right answer.
#[derive(Deserialize)]
struct Previous {
    text: String,
    answer: Option<String>,
}

#[derive(Deserialize)]
struct Leader {
    name: Option<String>,
    score: i64,
}

/// What `pages/public_server/event_quiz.html` shows.
#[derive(Serialize)]
struct QuizPage {
    server_id: String,
    title: String,
    is_presentation: bool,
    notice: Option<Notice>,
    shown: Option<Shown>,
    text: Texts,
}

#[derive(Serialize)]
struct Shown {
    header: Header,
    counter: Option<String>,
    is_over: bool,
    /// Where to sign in, for who has to before answering.
    sign_in: Option<String>,
    playing_as: Option<String>,
    /// Where the answers go.
    api: String,
    question: Option<Asked>,
    previous: Option<Right>,
    ranking: String,
    /// `None` before the first points, except on a big screen or at the end.
    leaders: Option<Vec<Ranked>>,
    /// The players' page, on a big screen.
    join: Option<String>,
}

#[derive(Serialize)]
struct Asked {
    id: String,
    text: String,
    image: Option<String>,
    options: Vec<Choice>,
    is_answered: bool,
}

#[derive(Serialize)]
struct Choice {
    letter: String,
    text: String,
    is_picked: bool,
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

type Signed = Result<SignedIn, Response>;

pub async fn quiz(
    path: Path<InPath>,
    engine: Extension<AEngine>,
    visitor: VisitorIp,
    headers: HeaderMap,
    member: Signed,
    request: Request,
) -> Response {
    let member = member.ok().map(|SignedIn(session)| session.username);
    let who = Who::Player(member);
    shown(path, engine, visitor, headers, who, request).await
}

pub async fn presentation(
    path: Path<InPath>,
    engine: Extension<AEngine>,
    visitor: VisitorIp,
    headers: HeaderMap,
    request: Request,
) -> Response {
    shown(path, engine, visitor, headers, Who::Screen, request).await
}

/// Who looks at the page.
enum Who {
    /// By name, once signed in.
    Player(Option<String>),
    Screen,
}

async fn shown(
    Path(InPath { guild_id, event_id }): Path<InPath>,
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    headers: HeaderMap,
    who: Who,
    request: Request,
) -> Response {
    if !is_plain(&event_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match opened(&engine, &guild_id, None, request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let named = json!({ "guild_id": guild_id, "event_id": event_id });
    let answer = read_answer_or_why::<Answer>(async move {
        let path = path_of(named)?;
        public_quiz::read(Extension(engine), visitor, headers, path).await
    })
    .await;
    let page = QuizPage::of(guild_id, &event_id, answer, who);
    rendered(request, TEMPLATE, "quiz", &page).await
}

impl QuizPage {
    fn of(server_id: String, event_id: &str, answer: Result<Answer, Refusal>, who: Who) -> Self {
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
            text: texts(TEXTS),
        }
    }
}

impl Question {
    fn asked(self) -> Asked {
        let choices = self.options.into_iter().enumerate();
        let picked = self.my_answer;
        Asked {
            is_answered: picked.is_some(),
            options: choices
                .map(|(place, text)| Choice {
                    letter: letter(place),
                    text,
                    is_picked: picked == Some(place),
                })
                .collect(),
            id: self.id,
            text: self.text,
            image: self.image_url.filter(|image| !image.is_empty()),
        }
    }
}

/// `A` to `J`, then their number.
fn letter(place: usize) -> String {
    match u8::try_from(place) {
        Ok(place @ 0..10) => char::from(b'A' + place).to_string(),
        _ => (place + 1).to_string(),
    }
}

impl Shown {
    fn of(answer: Answer, guild_id: &str, event_id: &str, who: Who) -> Self {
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
            api: format!("/api/public/guilds/{guild_id}/quizzes/{event_id}/answer"),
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
            join: (is_screen && !is_over).then(|| format!("{}{path}", SETTINGS.dashboard_url)),
            header: Header {
                server: answer.guild_name,
                server_icon: answer.guild_icon,
                title: answer.event.title,
                state,
            },
        }
    }
}
