//! The file of the answers.
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::{serde_json::Map, *},
};

use super::{
    Asked, InPath, known,
    saved::{Answer, Submission, answer_text, answerable_questions, every},
};
use base::common::web::response::Failure;
use guild_custom_forms as custom_forms;
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, read_answer},
    figures::csv_file::CsvFile,
    page::member_visit::Visit,
    writing::translated_texts::text,
};

/// A question that only heads a part of the form.
pub(super) const HEADING: &str = "section_header";

/// `/forms/{form}/responses.csv`: a column for each question, then one for each of
/// those taken away since.
pub async fn export_responses(
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Some(InPath { form, .. }) = known(in_path) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let search = asked
        .map(|Query(asked)| asked.q.to_lowercase())
        .unwrap_or_default();
    let (answer, responses) = tokio::join!(
        read_answer::<Answer>(async {
            custom_forms::read_one(
                visit.engine(),
                visit.member.clone(),
                path_with("form_id", &form)?,
            )
            .await
        }),
        every(&visit, &form)
    );
    let (Some(Answer { form: read }), Some(responses)) = (answer, responses) else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    // A file with some of them missing would pass for whole.
    if responses.submissions.len() < responses.total {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    }
    let questions = read.structure.map(|all| all.fields).unwrap_or_default();
    let found: Vec<&Submission> = responses
        .submissions
        .iter()
        .filter(|one| one.words().contains(&search))
        .collect();
    let mut columns: Vec<(&str, &str)> = answerable_questions(&questions)
        .into_iter()
        .map(|question| (question.id.as_str(), question.label.as_str()))
        .collect();
    let answered = found.iter().filter_map(|one| one.data.as_ref());
    for id in answered.flat_map(Map::keys) {
        let is_known = questions.iter().any(|question| question.id == *id)
            || columns.iter().any(|(known, _)| known == id);
        if !is_known {
            columns.push((id, id));
        }
    }
    let titles = ["cfr_discord_id", "cfr_col_user", "cfr_tag", "cfr_col_date"].map(text);
    let mut file = CsvFile::with_titles(
        ["ID"]
            .into_iter()
            .chain(titles.iter().map(String::as_str))
            .chain(columns.iter().map(|(_, label)| *label)),
    );
    for one in found {
        let answers: Vec<String> = columns
            .iter()
            .map(|(id, _)| one.answer(id).map(answer_text).unwrap_or_default())
            .collect();
        let about = [
            Some(&one.id),
            one.user_id.as_ref(),
            one.username.as_ref(),
            one.user_tag.as_ref(),
            Some(&one.created_at),
        ];
        file.add(
            about
                .into_iter()
                .map(|cell| cell.map_or("", String::as_str))
                .chain(answers.iter().map(String::as_str)),
        );
    }
    let day = Utc::now().format("%Y-%m-%d");
    Ok(file.download(&format!("responses-{form}_{day}.csv")))
}
