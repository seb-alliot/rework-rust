//! The prepared answers and the signatures.
use runique::{http::request::Request as Page, prelude::*};

use super::{Done, NEW, answer};
use crate::macros;
use base::common::web::{request::JsonBody, response::Failure};
use guild_tickets::{
    self as tickets,
    formulaires::{MacroDetails, Signature},
};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with, forms::htmx_forms::check_action,
        page::member_visit::Visit,
    },
    staff::answers::{answer_of_write, named},
};

/// `POST /tickets/macros/{macro_id}`: `new` for one more.
pub async fn save_macro(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<MacroDetails>(MacroDetails::NAME);
        let id = named(&request, "macro_id");
        let id = Some(id.as_str()).filter(|id| *id != NEW);
        let member = &visit.member;
        answer_of_write(tickets::setup::macros::save_sent(
            &engine, member, id, form, &request,
        ))
        .await?;
        let said = id.map_or("tmac_created", |_| "tmac_updated");
        Ok(Done::saying(said).closing("macro"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/macros/{macro_id}/switch/{state}`: `on` or `off`.
pub async fn switch_macro(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "macro_id");
    let is_on = named(&request, "state") == "on";
    let Some(body) = macros::switched(&visit, &id, is_on).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let done = answer_of_write(async {
        let (each, member) = (path_with("macro_id", &id)?, visit.member.clone());
        tickets::setup::macros::change(visit.engine(), member, each, JsonBody(body)).await
    })
    .await;
    let done = done.map(|_| Done::quietly().closing("macro"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/macros/{macro_id}/copy`.
pub async fn copy_macro(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "macro_id");
    let Some(body) = macros::copied(&visit, &id).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let member = visit.member.clone();
    let done = answer_of_write(async {
        tickets::setup::macros::add(visit.engine(), member, JsonBody(body)).await
    })
    .await;
    let done = done.map(|_| Done::saying("tkm2_duplicated").closing("macro"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/macros/{macro_id}/delete`.
pub async fn remove_macro(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "macro_id");
    let removed = answer_of_write(async {
        let each = path_with("macro_id", &id)?;
        tickets::setup::macros::remove(visit.engine(), visit.member.clone(), each).await
    })
    .await;
    let done = removed.map(|_| Done::saying("tmac_deleted").closing("macro"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/macros/signature/save`.
pub async fn save_signature(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<Signature>(Signature::NAME);
        let member = &visit.member;
        answer_of_write(tickets::setup::signature::write_sent(
            &engine, member, form, &request,
        ))
        .await?;
        Ok(Done::saying("tmac_sig_saved").closing("macro"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}
