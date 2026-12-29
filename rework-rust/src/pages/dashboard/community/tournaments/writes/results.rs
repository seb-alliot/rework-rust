//! The results and the times of the matches.
use runique::chrono::NaiveDateTime;
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{answer_here, named_in, who};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::done_by,
    visit::member_visit::{OwnVisit, Visit},
};
use guild_tournaments::{
    formulaires::{LobbyPlaces, MatchSchedule},
    results,
};
use tools::forms::htmx_forms::{check_action, why_refused};
use tools::writing::clock::Clock;

/// `POST /tournaments/{tournament_id}/results/{phase}/{stage}/{round}/{position}/{deed}`:
/// `score` for a duel, `places` for a lobby, `clear`.
pub async fn enter_result(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = named_in(&request)?;
    let deed = request.get_path("deed").unwrap_or_default();
    let mut said = "api_ok_tournament_result";
    let written = match deed {
        "score" => {
            check_action(&request).await?;
            let sent = request.prisme.checked_data();
            let score = sent.and_then(|sent| sent.get("score"));
            let scores: Vec<i64> = score
                .into_iter()
                .flat_map(|score| score.split('-'))
                .filter_map(|sets| sets.trim().parse().ok())
                .collect();
            let sent = JsonBody(json!({ "scores": scores }));
            done_by(results::enter_result(
                visit.engine(),
                who(&visit),
                path,
                sent,
            ))
            .await
        }
        "places" => {
            let form = request.form::<LobbyPlaces>(LobbyPlaces::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    let sent = JsonBody(form.into_form().body());
                    done_by(results::enter_result(
                        visit.engine(),
                        who(&visit),
                        path,
                        sent,
                    ))
                    .await
                }
                Err(form) => Err(why_refused(form.forms())),
            }
        }
        "clear" => {
            check_action(&request).await?;
            said = "api_ok_tournament_result_cleared";
            done_by(results::clear(visit.engine(), who(&visit), path)).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/schedule/{phase}/{stage}/{round}/{position}`
pub async fn schedule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = named_in(&request)?;
    let form = request.form::<MatchSchedule>(MatchSchedule::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let at = instant_of(&engine, &visit, form.starts_at()).await?;
            let sent = JsonBody(form.body(at));
            done_by(results::set_schedule(
                visit.engine(),
                who(&visit),
                path,
                sent,
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let said = "api_ok_tournament_schedule";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/history/{change_id}/undo`
pub async fn undo(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = named_in(&request)?;
    let written = done_by(results::undo(visit.engine(), who(&visit), path)).await;
    answer_here(&engine, &visit, request, written, "api_ok_tournament_undo").await
}

/// A time written on the clock of the server.
pub(super) async fn instant_of(
    engine: &AEngine,
    visit: &Visit,
    written: Option<NaiveDateTime>,
) -> Result<Option<DateTime<Utc>>, Failure> {
    let Some(written) = written else {
        return Ok(None);
    };
    let clock = Clock {
        zone: visit.timezone(engine).await?,
        now: Utc::now(),
    };
    Ok(Some(clock.instant(written)))
}
