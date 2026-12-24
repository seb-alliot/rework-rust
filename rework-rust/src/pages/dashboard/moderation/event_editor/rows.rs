//! The questions of a quiz and the challenges of a CTF: each one is a form of its
//! own, added, saved and deleted alone. Kept here, in the database: Discord only
//! shows them once the event is played.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    address_of,
    answer::{self, Event},
    event_in, named, texts,
};
use crate::{
    common::{db::short_id, response::Failure},
    entities::event::EventType,
    formulaires::events::{
        CtfChallenge, MOST_OPTIONS, QuizQuestion, WrittenChallenge, WrittenQuestion,
    },
    guild::events::contents::Contents,
    pages::dashboard::shared::{
        form_choices::{self, Choice, keeping},
        htmx_forms::{check_token, is_from_htmx, refused, saved, why_refused},
        member_visit::{Visit, render_page},
        translated_texts::{Texts, text, texts as read_texts},
    },
};

const QUESTION: &str = "pages/dashboard/moderation/_event_question.html";
const OPTION: &str = "pages/dashboard/moderation/_event_question_option.html";
const CHALLENGE: &str = "pages/dashboard/moderation/_event_challenge.html";

/// Where a row is sent.
#[derive(Serialize)]
struct Place {
    /// What tells its fields from those of the others.
    key: String,
    action: String,
    /// `None` for one never saved: it is only taken off the page.
    delete: Option<String>,
    /// One more option in a question.
    options: String,
    /// The event is under way: none is added nor taken off.
    is_live: bool,
}

impl Place {
    /// `list`: `questions` or `challenges`; `id`: `None` for a new one.
    fn of(editor: &str, list: &str, id: Option<&str>, is_live: bool) -> Self {
        let options = format!("{editor}/questions/option");
        let Some(id) = id else {
            return Self {
                options,
                key: format!("new-{}", short_id()),
                action: format!("{editor}/{list}"),
                delete: None,
                is_live,
            };
        };
        let action = format!("{editor}/{list}/{}", urlencoding::encode(id));
        Self {
            key: id.to_string(),
            delete: Some(format!("{action}/delete")),
            action,
            options,
            is_live,
        }
    }
}

/// `components/events/quiz_questions.html`.
#[derive(Serialize)]
pub struct QuestionRow {
    form: QuizQuestion,
    place: Place,
    text: String,
    image_url: String,
    options: Vec<OptionRow>,
}

#[derive(Serialize)]
struct OptionRow {
    /// Its field, and what the mark of the right one sends.
    name: String,
    number: usize,
    text: String,
    is_right: bool,
}

impl OptionRow {
    fn of(number: usize, text: String, is_right: bool) -> Self {
        Self {
            name: QuizQuestion::option(number),
            number,
            text,
            is_right,
        }
    }
}

impl QuestionRow {
    fn of(form: QuizQuestion, place: Place) -> Self {
        let written = form.written();
        let options = written.options.into_iter().enumerate();
        Self {
            place,
            text: written.text,
            image_url: written.image_url.unwrap_or_default(),
            options: options
                .map(|(at, text)| OptionRow::of(at, text, at == written.right))
                .collect(),
            form,
        }
    }

    /// The questions of `event`, as they are saved.
    pub fn of_event(request: &Page, event: &Event, guild_id: &str) -> Vec<Self> {
        let editor = address_of(guild_id, &event.id);
        let rows = event.questions.iter().map(|question| {
            let mut form = request.form::<QuizQuestion>(QuizQuestion::NAME);
            form.show(WrittenQuestion {
                text: question.text.clone(),
                image_url: question.image_url.clone(),
                options: question.options.clone(),
                right: question.correct_option_index.try_into().unwrap_or(0),
            });
            let id = Some(question.id.as_str());
            Self::of(form, Place::of(&editor, "questions", id, event.is_live()))
        });
        rows.collect()
    }
}

/// `components/events/ctf_challenges.html`.
#[derive(Serialize)]
pub struct ChallengeRow {
    form: CtfChallenge,
    place: Place,
    title: String,
    description: String,
    flag: String,
    points: i32,
    xp_reward: i32,
    role: String,
    roles: Vec<Choice>,
    image_url: String,
}

impl ChallengeRow {
    fn of(form: CtfChallenge, roles: Vec<Choice>, place: Place) -> Self {
        let written = form.written();
        Self {
            form,
            place,
            title: written.title,
            description: written.description,
            flag: written.flag,
            points: written.points,
            xp_reward: written.xp_reward,
            role: written.role_id.unwrap_or_default(),
            roles,
            image_url: written.image_url.unwrap_or_default(),
        }
    }

    /// The challenges of `event`, as they are saved.
    pub async fn of_event(request: &Page, event: &Event, visit: &Visit) -> Vec<Self> {
        let editor = address_of(visit.guild_id(), &event.id);
        let roles = form_choices::roles(visit).await.unwrap_or_default();
        let rows = event.ctf_challenges.iter().map(|challenge| {
            let roles = keeping(roles.clone(), &[&challenge.role_id_reward], "@");
            let mut form = request.form::<CtfChallenge>(CtfChallenge::NAME);
            form.offer(named(roles.clone()));
            form.show(&challenge.written());
            let id = Some(challenge.id.as_str());
            let place = Place::of(&editor, "challenges", id, event.is_live());
            Self::of(form, roles, place)
        });
        rows.collect()
    }
}

impl answer::Challenge {
    fn written(&self) -> WrittenChallenge {
        WrittenChallenge {
            title: self.title.clone(),
            description: self.description.clone().unwrap_or_default(),
            flag: self.flag.clone(),
            points: self.points,
            xp_reward: self.xp_reward,
            role_id: self.role_id_reward.clone(),
            image_url: self.image_url.clone(),
        }
    }
}

/// What the templates of a row alone read.
#[derive(Serialize)]
struct Shown<Row: Serialize> {
    row: Row,
    text: Texts,
}

fn draw<Row: Serialize>(request: Page, template: &str, row: Row) -> Response {
    let shown = Shown {
        row,
        text: read_texts(texts::TEXTS),
    };
    render_page(request, template, None, "shown", &shown)
}

/// `GET /events/edit/{event_id}/questions/new`: one more question to fill in.
pub async fn new_question(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let quiz = Contents::of(&engine, &visit.member, &event_id, EventType::Quiz).await?;
    quiz.check_not_live()?;
    let mut form = request.form::<QuizQuestion>(QuizQuestion::NAME);
    form.show(WrittenQuestion {
        text: text("eve_new_question_default"),
        image_url: None,
        options: vec!["Option 1".to_string(), "Option 2".to_string()],
        right: 0,
    });
    let editor = address_of(visit.guild_id(), &event_id);
    let row = QuestionRow::of(form, Place::of(&editor, "questions", None, false));
    Ok(draw(request, QUESTION, row))
}

/// `GET /events/edit/{event_id}/questions/option`: one more option in a question.
/// Those it has are sent along: the new one comes after them.
pub async fn new_option(Query(written): Query<StrMap>, _visit: Visit, request: Page) -> Response {
    let used = written
        .keys()
        .filter_map(|name| QuizQuestion::number_in(name));
    let used: Vec<usize> = used.collect();
    if used.len() >= MOST_OPTIONS {
        return StatusCode::NO_CONTENT.into_response();
    }
    let next = used.iter().max().map_or(0, |last| last + 1);
    let text = format!("Option {}", used.len() + 1);
    draw(request, OPTION, OptionRow::of(next, text, false))
}

/// `POST /events/edit/{event_id}/questions`, for a new one, and
/// `…/questions/{question_id}`.
pub async fn save_question(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let editor = address_of(visit.guild_id(), &event_id);
    let id = request.get_path("question_id").map(str::to_string);
    let quiz = Contents::of(&engine, &visit.member, &event_id, EventType::Quiz).await?;
    let is_live = quiz.check_not_live().is_err();
    let place = |id: Option<&str>| Place::of(&editor, "questions", id, is_live);
    let form = match ValidationForm::try_form(QuizQuestion::sent(&request), &request).await {
        Ok(form) => form.into_form(),
        Err(form) if is_from_htmx(&request.headers) => {
            let row = QuestionRow::of(form, place(id.as_deref()));
            return Ok(draw(request, QUESTION, row));
        }
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &editor).await),
    };
    let written = form.written();
    let id = match id {
        Some(id) => quiz.change_question(&id, written).await.map(|()| Some(id)),
        None => quiz
            .add_questions(vec![written])
            .await
            .map(|ids| ids.into_iter().next()),
    };
    match id {
        Err(why) => Ok(refused(&request, why, &editor).await),
        Ok(_) if !is_from_htmx(&request.headers) => Ok(Redirect::to(&editor).into_response()),
        Ok(id) => {
            let row = QuestionRow::of(form, place(id.as_deref()));
            Ok(saved(draw(request, QUESTION, row)))
        }
    }
}

/// `POST /events/edit/{event_id}/questions/{question_id}/delete`
pub async fn delete_question(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let id = request.get_path("question_id").unwrap_or_default();
    let event_id = event_in(&request).unwrap_or_default();
    let quiz = Contents::of(&engine, &visit.member, &event_id, EventType::Quiz).await?;
    let removed = quiz.remove_question(id).await;
    Ok(taken_off(&visit, &request, &event_id, removed).await)
}

/// `GET /events/edit/{event_id}/challenges/new`: one more challenge to fill in.
pub async fn new_challenge(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let ctf = Contents::of(&engine, &visit.member, &event_id, EventType::Ctf).await?;
    ctf.check_not_live()?;
    let roles = form_choices::roles(&visit).await.unwrap_or_default();
    let mut form = request.form::<CtfChallenge>(CtfChallenge::NAME);
    form.offer(named(roles.clone()));
    form.show(&WrittenChallenge {
        title: text("eve_new_challenge_default"),
        description: String::new(),
        flag: "FLAG{...}".to_string(),
        points: 100,
        xp_reward: 0,
        role_id: None,
        image_url: None,
    });
    let editor = address_of(visit.guild_id(), &event_id);
    let row = ChallengeRow::of(form, roles, Place::of(&editor, "challenges", None, false));
    Ok(draw(request, CHALLENGE, row))
}

/// `POST /events/edit/{event_id}/challenges`, for a new one, and
/// `…/challenges/{challenge_id}`.
pub async fn save_challenge(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let editor = address_of(visit.guild_id(), &event_id);
    let id = request.get_path("challenge_id").map(str::to_string);
    let ctf = Contents::of(&engine, &visit.member, &event_id, EventType::Ctf).await?;
    let is_live = ctf.check_not_live().is_err();
    let place = |id: Option<&str>| Place::of(&editor, "challenges", id, is_live);
    let roles = form_choices::roles(&visit).await.unwrap_or_default();
    let mut form = request.form::<CtfChallenge>(CtfChallenge::NAME);
    // The one it has stays, gone from the server or not.
    let picked = form.written().role_id;
    let roles = keeping(roles, &[&picked], "@");
    form.offer(named(roles.clone()));
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) if is_from_htmx(&request.headers) => {
            let row = ChallengeRow::of(form, roles, place(id.as_deref()));
            return Ok(draw(request, CHALLENGE, row));
        }
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &editor).await),
    };
    let written = form.written();
    let id = match id {
        Some(id) => ctf.change_challenge(&id, written).await.map(|()| id),
        None => ctf.add_challenge(written).await,
    };
    match id {
        Err(why) => Ok(refused(&request, why, &editor).await),
        Ok(_) if !is_from_htmx(&request.headers) => Ok(Redirect::to(&editor).into_response()),
        Ok(id) => {
            let row = ChallengeRow::of(form, roles, place(Some(&id)));
            Ok(saved(draw(request, CHALLENGE, row)))
        }
    }
}

/// `POST /events/edit/{event_id}/challenges/{challenge_id}/delete`
pub async fn delete_challenge(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let id = request.get_path("challenge_id").unwrap_or_default();
    let event_id = event_in(&request).unwrap_or_default();
    let ctf = Contents::of(&engine, &visit.member, &event_id, EventType::Ctf).await?;
    let removed = ctf.remove_challenge(id).await;
    Ok(taken_off(&visit, &request, &event_id, removed).await)
}

/// Nothing: it takes the place of the row.
async fn taken_off(
    visit: &Visit,
    request: &Page,
    event_id: &str,
    removed: Result<(), Failure>,
) -> Response {
    let editor = address_of(visit.guild_id(), event_id);
    match removed {
        Err(why) => refused(request, why, &editor).await,
        Ok(()) if is_from_htmx(&request.headers) => StatusCode::OK.into_response(),
        Ok(()) => Redirect::to(&editor).into_response(),
    }
}

/// The questions just read from a file, saved under `ids`.
pub(super) fn draw_questions(
    request: Page,
    editor: &str,
    questions: Vec<(String, WrittenQuestion)>,
) -> Response {
    let rows = questions.into_iter().map(|(id, written)| {
        let mut form = request.form::<QuizQuestion>(QuizQuestion::NAME);
        form.show(written);
        QuestionRow::of(form, Place::of(editor, "questions", Some(&id), false))
    });
    let rows: Vec<QuestionRow> = rows.collect();
    draw(
        request,
        "pages/dashboard/moderation/_event_questions.html",
        rows,
    )
}
