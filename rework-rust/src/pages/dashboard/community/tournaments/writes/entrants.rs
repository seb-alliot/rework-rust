//! Who plays.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{answer_here, id_in, named, tournament_path};
use crate::{PATH, show};
use base::common::web::response::Failure;
use guild_tournaments::formulaires::{EntrantChange, PastedNames};
use pages_core::dashboard::{
    community::bot_deeds::ask_bot,
    shared::{
        forms::htmx_forms::{
            check_action, check_token, is_from_htmx, refused, saying_failed, why_refused,
        },
        page::{
            member_visit::{OwnVisit, Visit},
            opened_page::OpenedPage,
        },
    },
};

/// `POST /tournaments/{tournament_id}/entrants/add`: a member or a name.
pub async fn add_entrant(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("{}/entrants", tournament_path(&id_in(&request)?));
    let written = send_entrant(&visit, &request, Method::POST, &path).await;
    let said = "api_ok_tournament_entrant_add";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/paste`: several names.
pub async fn paste_entrants(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("{}/entrants/bulk", tournament_path(&id_in(&request)?));
    let form = request.form::<PastedNames>(PastedNames::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => ask_bot(&visit, Method::POST, &path, &form.into_form().body()).await,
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
    let path = format!("{}/entrants/order", tournament_path(&id_in(&request)?));
    let sent = json!({ "entrantIds": ids });
    let Err(failure) = ask_bot(&visit, Method::PUT, &path, &sent).await else {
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
    let mut page = show(&engine, &visit, request, opened.asked()).await?;
    // The form targets itself, for a move to dim nothing.
    let whole_page = HeaderValue::from_static("#tournaments");
    page.headers_mut().insert("hx-retarget", whole_page);
    Ok(saying_failed(page, &why))
}

/// `POST /tournaments/{tournament_id}/entrants/waiting/{user_id}`: lets in one who
/// waits.
pub async fn admit(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("{}/entrants", tournament_path(&id_in(&request)?));
    let sent = json!({ "userId": request.get_path("user_id") });
    let written = ask_bot(&visit, Method::POST, &path, &sent).await;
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
    let path = entrant_in(&request)?;
    let written = send_entrant(&visit, &request, Method::PATCH, &path).await;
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
    let path = entrant_in(&request)?;
    let (method, path, sent, said) = match request.get_path("deed") {
        Some("withdraw") => (
            Method::PUT,
            format!("{path}/withdrawn"),
            json!({ "withdrawn": true }),
            "api_ok_tournament_withdrawn",
        ),
        Some("reinstate") => (
            Method::PUT,
            format!("{path}/withdrawn"),
            json!({ "withdrawn": false }),
            "api_ok_tournament_reinstated",
        ),
        Some("remove") => (
            Method::DELETE,
            path,
            json!({}),
            "api_ok_tournament_entrant_remove",
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_bot(&visit, method, &path, &sent).await;
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/{entrant_id}/players/add`
pub async fn add_player(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("{}/members", entrant_in(&request)?);
    let written = send_entrant(&visit, &request, Method::POST, &path).await;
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
    let player = named(&request, "user_id");
    let path = format!("{}/members/{player}", entrant_in(&request)?);
    let written = ask_bot(&visit, Method::DELETE, &path, &json!({})).await;
    let said = "api_ok_tournament_entrant_update";
    answer_here(&engine, &visit, request, written, said).await
}

async fn send_entrant(
    visit: &Visit,
    request: &Page,
    method: Method,
    path: &str,
) -> Result<Value, Failure> {
    let form = request.form::<EntrantChange>(EntrantChange::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => ask_bot(visit, method, path, &form.into_form().body()).await,
        Err(form) => Err(why_refused(form.forms())),
    }
}

fn entrant_in(request: &Page) -> Result<String, Failure> {
    let entrant = named(request, "entrant_id");
    Ok(format!(
        "{}/entrants/{entrant}",
        tournament_path(&id_in(request)?)
    ))
}
