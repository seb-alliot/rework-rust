//! Who plays.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{answer_here, named_in, who};
use crate::{PATH, show};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::done_by,
    visit::{member_visit::OwnVisit, opened_page::OpenedPage},
};
use guild_tournaments::{
    entrants,
    formulaires::{EntrantChange, PastedNames},
};
use tools::forms::{
    htmx_forms::{check_action, check_token, is_from_htmx, refused, saying_failed, why_refused},
    htmx_places::placed_in,
};

/// `POST /tournaments/{tournament_id}/entrants/add`: a member or a name.
pub async fn add_entrant(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = named_in(&request)?;
    let written = match sent_entrant(&request).await {
        Ok(sent) => done_by(entrants::add(visit.engine(), who(&visit), path, sent)).await,
        Err(failure) => Err(failure),
    };
    let said = "api_ok_tournament_entrant_add";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/paste`: several names.
pub async fn paste_entrants(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = named_in(&request)?;
    let form = request.form::<PastedNames>(PastedNames::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = JsonBody(form.into_form().body());
            done_by(entrants::add_several(
                visit.engine(),
                who(&visit),
                path,
                sent,
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let said = "api_ok_tournament_entrants_added";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/order`: the rows are already moved in the
/// page. Refused, it is drawn again as it was.
pub async fn order_entrants(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let sent = request.prisme.checked_data();
    let ids = sent.and_then(|sent| sent.get("entrantIds"));
    let ids: Vec<_> = ids
        .into_iter()
        .flat_map(|ids| ids.split(','))
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .collect();
    let path = named_in(&request)?;
    let sent = JsonBody(json!({ "entrantIds": ids }));
    let written = done_by(entrants::order(visit.engine(), who(&visit), path, sent)).await;
    let Err(failure) = written else {
        if is_from_htmx(&request.headers) {
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        let opened = OpenedPage::of(&visit, &request, PATH);
        return Ok(opened.again(&request, "").await);
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    let why = match &failure {
        Failure::Refused(_, said) => said["error"].as_str().map(str::to_string),
        _ => None,
    };
    let Some(why) = why.filter(|_| is_from_htmx(&request.headers)) else {
        return Ok(refused(&request, failure, &opened.address()).await);
    };
    let page = show(&engine, &visit, request, opened.asked()).await?;
    // The form targets itself, for a move to dim nothing.
    Ok(saying_failed(placed_in("#tournaments", page), &why))
}

/// `POST /tournaments/{tournament_id}/entrants/waiting/{user_id}`: lets in one who
/// waits.
pub async fn admit(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = named_in(&request)?;
    let sent = JsonBody(json!({ "userId": request.get_path("user_id") }));
    let written = done_by(entrants::add(visit.engine(), who(&visit), path, sent)).await;
    let said = "api_ok_tournament_entrant_add";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/{entrant_id}/change`: another name, or
/// someone else in their place.
pub async fn change_entrant(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = named_in(&request)?;
    let written = match sent_entrant(&request).await {
        Ok(sent) => done_by(entrants::change(visit.engine(), who(&visit), path, sent)).await,
        Err(failure) => Err(failure),
    };
    let said = "api_ok_tournament_entrant_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/{entrant_id}/{deed}`: `withdraw`,
/// `reinstate` or `remove`.
pub async fn settle_entrant(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = named_in(&request)?;
    let (here, member) = (visit.engine(), who(&visit));
    let withdrawn = |gives_up: bool| JsonBody(json!({ "withdrawn": gives_up }));
    let (written, said) = match request.get_path("deed") {
        Some("withdraw") => (
            done_by(entrants::withdraw(here, member, path, withdrawn(true))).await,
            "api_ok_tournament_withdrawn",
        ),
        Some("reinstate") => (
            done_by(entrants::withdraw(here, member, path, withdrawn(false))).await,
            "api_ok_tournament_reinstated",
        ),
        Some("remove") => (
            done_by(entrants::remove(here, member, path)).await,
            "api_ok_tournament_entrant_remove",
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/{entrant_id}/players/add`
pub async fn add_player(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = named_in(&request)?;
    let written = match sent_entrant(&request).await {
        Ok(sent) => {
            done_by(entrants::add_player(
                visit.engine(),
                who(&visit),
                path,
                sent,
            ))
            .await
        }
        Err(failure) => Err(failure),
    };
    let said = "api_ok_tournament_entrant_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/{entrant_id}/players/{user_id}/remove`
pub async fn remove_player(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = named_in(&request)?;
    let written = done_by(entrants::remove_player(visit.engine(), who(&visit), path)).await;
    let said = "api_ok_tournament_entrant_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// The member or the name the form gives.
async fn sent_entrant(request: &Page) -> Result<JsonBody, Failure> {
    let form = request.form::<EntrantChange>(EntrantChange::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(JsonBody(form.into_form().body())),
        Err(form) => Err(why_refused(form.forms())),
    }
}
