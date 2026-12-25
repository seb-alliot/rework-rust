//! `POST /events/edit/{event_id}/questions/import`: the questions of a spreadsheet,
//! with the columns `Question`, `Option 1`… and the right answer, a letter or a
//! number. They are added after those of the quiz.
use runique::{http::request::Request as Page, prelude::*};

use super::{address_of, event_in, rows::draw_questions};
use base::common::web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use entities_community_life::event::EventType;
use guild_events::{
    contents::Contents,
    formulaires::{MOST_OPTIONS, QuestionsFile, WrittenQuestion},
};
use tools::{
    forms::htmx_forms::{is_from_htmx, refused, why_refused, with_failure_message},
    writing::translated_texts::text,
};

pub async fn import_questions(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let editor = address_of(visit.guild_id(), &event_id);
    let quiz = Contents::of(&engine, &visit.member, &event_id, EventType::Quiz).await?;
    let form = request.form::<QuestionsFile>(QuestionsFile::NAME);
    let read = match ValidationForm::try_form(form, &request).await {
        Ok(form) => questions_in(&form.into_form().content()),
        Err(form) => Err(why_refused(form.forms())),
    };
    let added = match read {
        Ok(questions) => {
            let ids = quiz.add_questions(questions.clone()).await;
            ids.map(|ids| ids.into_iter().zip(questions).collect())
        }
        Err(why) => Err(why),
    };
    match added {
        Err(why) => Ok(refused(&request, why, &editor).await),
        Ok(_) if !is_from_htmx(&request.headers) => Ok(Redirect::to(&editor).into_response()),
        Ok(added) => {
            let part = draw_questions(request, &editor, added);
            Ok(with_failure_message(part, &text("eve_saved_toast")))
        }
    }
}

fn questions_in(content: &str) -> Result<Vec<WrittenQuestion>, Failure> {
    let mut lines = content.lines().filter(|line| !line.trim().is_empty());
    let Some(header) = lines.next() else {
        return Ok(Vec::new());
    };
    let separator = ['\t', ';'].into_iter().find(|mark| header.contains(*mark));
    let separator = separator.unwrap_or(',');
    let columns: Vec<String> = header
        .split(separator)
        .map(|column| column.trim().to_lowercase())
        .collect();
    let question_at = columns
        .iter()
        .position(|column| column.contains("question"));
    let answer_at = columns
        .iter()
        .position(|column| column.contains("réponse") || column.contains("reponse"));
    let options_at: Vec<usize> = (0..columns.len())
        .filter(|at| columns[*at].starts_with("option"))
        .collect();
    let (Some(question_at), Some(answer_at), false) =
        (question_at, answer_at, options_at.is_empty())
    else {
        let why = text("eve_csv_format_error");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let read = lines.map(|line| {
        let cells: Vec<&str> = line.split(separator).map(str::trim).collect();
        let cell = |at: usize| cells.get(at).copied().filter(|cell| !cell.is_empty());
        let mut options: Vec<String> = options_at
            .iter()
            .filter_map(|at| cell(*at))
            .take(MOST_OPTIONS)
            .map(str::to_string)
            .collect();
        let right = place_of(cell(answer_at).unwrap_or_default());
        let right = right.min(options.len().saturating_sub(1));
        if options.is_empty() {
            options = vec!["Option 1".to_string(), "Option 2".to_string()];
        }
        WrittenQuestion {
            text: cell(question_at)
                .map_or_else(|| text("eve_new_question_default"), str::to_string),
            image_url: None,
            options,
            right,
        }
    });
    Ok(read.collect())
}

/// `B` or `2` for the second option; the first one for want of an answer.
fn place_of(answer: &str) -> usize {
    let mut letters = answer.chars();
    if let (Some(letter), None) = (letters.next(), letters.next())
        && letter.is_ascii_alphabetic()
    {
        return usize::from(letter.to_ascii_uppercase() as u8 - b'A');
    }
    let digits: String = answer.chars().take_while(char::is_ascii_digit).collect();
    digits
        .parse()
        .map_or(0, |place: usize| place.saturating_sub(1))
}
