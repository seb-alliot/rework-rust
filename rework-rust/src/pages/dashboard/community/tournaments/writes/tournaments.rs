//! The tournament itself: added, started, laid out.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::IgnoredAny,
};

use super::{
    answer, answer_here, id_in, not_found, results::instant_of, tournament_path, unreadable,
};
use crate::{
    Asked, detail_of, hand_layout,
    sheet::{copy_of, has_no_draw},
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::{ask_bot, refused_by},
    visit::member_visit::{OwnVisit, Visit},
};
use form_shared::sent_columns::checked;
use guild_core::access::Own;
use guild_tournaments::{
    drafts,
    formulaires::{StartChoice, TournamentDetails},
};
use tools::{
    answers::route_answers::{path_with, read_answer_or_why},
    forms::htmx_forms::{check_action, check_token, why_refused},
};

/// `POST /tournaments/add`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<TournamentDetails>(TournamentDetails::NAME);
    let at = instant_of(&engine, &visit, form.scheduled_at()).await?;
    let at = at.map(|at| at.naive_utc());
    let created = drafts::create_sent(&engine, &visit.member, form, at, &request);
    let created = read_answer_or_why::<IgnoredAny>(created).await;
    let written = created.map(drop).map_err(refused_by);
    let said = "api_ok_tournament_create";
    answer(&engine, &visit, request, written, said, Asked::default()).await
}

/// `POST /tournaments/{tournament_id}/save`
pub async fn save(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = id_in(&request)?;
    let mut form = request.form::<TournamentDetails>(TournamentDetails::NAME);
    form.with_numbers_in_limits();
    let at = instant_of(&engine, &visit, form.scheduled_at()).await?;
    let changes = checked(form, &request).await.map(|form| {
        let nothing = StrMap::new();
        form.body(request.prisme.checked_data().unwrap_or(&nothing), at)
    });
    let written = match changes {
        Ok(changes) => {
            let path = tournament_path(&id);
            let changed = ask_bot(&visit, Method::PATCH, &path, &changes).await;
            changed.map(drop)
        }
        Err(failure) => Err(failure),
    };
    let said = "api_ok_tournament_update";
    answer(&engine, &visit, request, written, said, Asked::sheet(id)).await
}

/// `POST /tournaments/{tournament_id}/copy`: the copy is opened.
pub async fn copy(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = id_in(&request)?;
    let written = match detail_of(&visit, &id).await {
        Some(detail) => create(&visit, copy_of(&detail.tournament)).await,
        None => Err(unreadable()),
    };
    let copy = written.as_ref().ok().and_then(|copy| copy["id"].as_str());
    let opened = copy.map_or_else(Asked::default, |copy| Asked::sheet(copy.to_string()));
    let written = written.map(drop);
    let said = "api_ok_tournament_duplicate";
    answer(&engine, &visit, request, written, said, opened).await
}

/// `POST /tournaments/{tournament_id}/start`
pub async fn start(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = id_in(&request)?;
    let form = request.form::<StartChoice>(StartChoice::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let seeding = match form.seeding() {
                // Nothing is left to draw.
                "live" if is_laid_out(&visit, &id).await => "order",
                seeding => seeding,
            };
            let path = format!("{}/start", tournament_path(&id));
            ask_bot(&visit, Method::POST, &path, &json!({ "seeding": seeding })).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer_here(&engine, &visit, request, written, "api_ok_tournament_start").await
}

async fn is_laid_out(visit: &Visit, id: &str) -> bool {
    let detail = detail_of(visit, id).await;
    detail.is_some_and(|detail| has_no_draw(&detail.tournament))
}

/// `POST /tournaments/{tournament_id}/{deed}`: `publish`, `reopen`, `cancel` or
/// `delete`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = id_in(&request)?;
    let (deed, said) = match request.get_path("deed") {
        Some("publish") => ("publish", "api_ok_tournament_publish"),
        Some("reopen") => ("reopen", "api_ok_tournament_reopen"),
        Some("cancel") => ("cancel", "api_ok_tournament_cancel"),
        Some("delete") => {
            let written = remove(&visit, &id).await;
            let said = "api_ok_tournament_delete";
            return answer(&engine, &visit, request, written, said, Asked::default()).await;
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let path = format!("{}/{deed}", tournament_path(&id));
    let written = ask_bot(&visit, Method::POST, &path, &json!({})).await;
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/layout/{phase}`: the matches picked by hand.
pub async fn lay_out(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let written = save_layout(&visit, &request, false).await?;
    let said = "api_ok_tournament_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/layout/{phase}/reset`: back to the automatic
/// order.
pub async fn reset_layout(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let written = save_layout(&visit, &request, true).await?;
    let said = "api_ok_tournament_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// The bot takes every phase at once.
async fn save_layout(
    visit: &Visit,
    request: &Page,
    is_automatic: bool,
) -> Result<Result<Value, Failure>, Failure> {
    let id = id_in(request)?;
    let Some(detail) = detail_of(visit, &id).await else {
        return Ok(Err(unreadable()));
    };
    let index = request.get_path_as::<usize>("phase").unwrap_or(usize::MAX);
    let mut phases = detail.tournament.phases;
    let (Some(phase), Some(view)) = (phases.get_mut(index), detail.board.phases.get(index)) else {
        return Err(not_found());
    };
    phase.layout = if is_automatic {
        None
    } else {
        let sent = request.prisme.checked_data();
        let room_of = |field: &str| sent?.get(field)?.parse().ok();
        match hand_layout::picked_matches(view, room_of) {
            Ok(layout) => Some(layout),
            Err(why) => return Ok(Err(Failure::refused(StatusCode::BAD_REQUEST, &why))),
        }
    };
    Ok(ask_bot(
        visit,
        Method::PATCH,
        &tournament_path(&id),
        &json!({ "phases": phases }),
    )
    .await)
}

async fn create(visit: &Visit, tournament: Value) -> Result<Value, Failure> {
    let member = Own(visit.member.clone());
    let created = drafts::create(visit.engine(), member, JsonBody(tournament));
    read_answer_or_why::<Value>(created)
        .await
        .map_err(refused_by)
}

async fn remove(visit: &Visit, id: &str) -> Result<(), Failure> {
    read_answer_or_why::<IgnoredAny>(async {
        let named = path_with("tournament_id", id)?;
        let sent = visit.request_with(Method::DELETE, &tournament_path(id), &json!({}));
        drafts::remove(visit.engine(), Own(visit.member.clone()), named, sent).await
    })
    .await
    .map(drop)
    .map_err(refused_by)
}
