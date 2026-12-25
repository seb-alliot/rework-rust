//! The questions of a quiz.
use runique::{http::request::Request as Page, prelude::*};

use super::{Place, draw, taken_off};
use crate::{address_of, answer::Event, event_in};
use base::common::web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use entities_community_life::event::EventType;
use guild_events::{
    contents::Contents,
    formulaires::{MOST_OPTIONS, QuizQuestion, WrittenQuestion},
};
use tools::{
    forms::htmx_forms::{check_token, is_from_htmx, refused, saved_form, why_refused},
    writing::translated_texts::text,
};

const QUESTION: &str = "pages/dashboard/moderation/_event_question.html";

const OPTION: &str = "pages/dashboard/moderation/_event_question_option.html";

/// `components/events/quiz_questions.html`.
#[derive(Serialize)]
pub struct QuestionRow {
    pub(super) form: QuizQuestion,
    place: Place,
    text: String,
    pub(super) image_url: String,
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
    pub(super) fn of(number: usize, text: String, is_right: bool) -> Self {
        Self {
            name: QuizQuestion::option(number),
            number,
            text,
            is_right,
        }
    }
}

impl QuestionRow {
    pub(super) fn of(form: QuizQuestion, place: Place) -> Self {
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
            Ok(saved_form(draw(request, QUESTION, row)))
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

/// The questions just read from a file, saved under `ids`.
pub(crate) fn draw_questions(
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
