//! `/dashboard/{guild_id}/recruitment/candidatures.csv` and `.json`: the
//! candidatures the list shows, as a file.
use runique::{
    axum::{extract::rejection::QueryRejection, http::header},
    prelude::{
        serde_json::{self, Value as Json},
        *,
    },
};

use super::{
    Asked,
    candidates::{View, status_label},
    candidatures_and_forms,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use tools::{figures::csv_file::CsvFile, writing::translated_texts::text};

/// `kotbo_candidatures_2026-12-22.csv`: the day is the one of UTC, as in the
/// dashboard.
fn file_name(kind: &str) -> String {
    format!(
        "kotbo_candidatures_{}.{kind}",
        Utc::now().format("%Y-%m-%d")
    )
}

pub async fn csv(
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let view = View::of(asked);
    let (Some(all), forms) = candidatures_and_forms(&visit, false).await else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let titles = [
        "sc_col_date",
        "export_col_candidate",
        "mcm_discord_id",
        "export_col_email",
        "export_col_position_form",
        "sc_col_status",
        "recruit_interview_notes_label",
        "recruit_answers_title",
    ]
    .map(text);
    let mut file =
        CsvFile::with_titles(["ID"].into_iter().chain(titles.iter().map(String::as_str)));
    for candidate in view.kept(&all, &forms) {
        let read = &candidate.read;
        let name = read.name();
        let status = status_label(&read.status);
        let answers: Vec<String> = read
            .answers(&forms)
            .into_iter()
            .map(|(question, answer)| format!("{}: {answer}", forms.question(question)))
            .collect();
        let answers = answers.join(" | ");
        let cells = [
            read.id.as_str(),
            read.created_at.as_str(),
            &name,
            read.discord_id.as_deref().unwrap_or_default(),
            read.email.as_deref().unwrap_or_default(),
            forms.name_or_id(read.form()),
            status.as_str(),
            read.notes.as_deref().unwrap_or_default(),
            answers.as_str(),
        ];
        file.add(cells.into_iter());
    }
    Ok(file.download(&file_name("csv")))
}

/// The candidatures as the bot gives them.
pub async fn json(
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let view = View::of(asked);
    let (Some(all), forms) = candidatures_and_forms(&visit, true).await else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let kept: Vec<&Json> = view
        .kept(&all, &forms)
        .into_iter()
        .filter_map(|candidate| candidate.sent.as_ref())
        .collect();
    let Ok(written) = serde_json::to_string_pretty(&kept) else {
        return Ok(StatusCode::INTERNAL_SERVER_ERROR.into_response());
    };
    let headers = [
        (
            header::CONTENT_TYPE,
            "application/json; charset=utf-8".to_string(),
        ),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", file_name("json")),
        ),
        (header::CACHE_CONTROL, "private, no-store".to_string()),
    ];
    Ok((headers, written).into_response())
}
