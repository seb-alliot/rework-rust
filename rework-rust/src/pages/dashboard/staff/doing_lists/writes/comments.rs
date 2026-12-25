//! The comments of a card.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{card_answer, card_in, file_of, named};
use base::common::web::{request::JsonBody, response::Failure};
use dashboard_frame::{staff::answers::answer_of_write, visit::member_visit::OwnVisit};
use guild_core::access::Own;
use guild_doing_lists::{card_thread, formulaires::CardComment};
use tools::{
    answers::route_answers::path_of,
    forms::htmx_forms::{check_action, refused, why_refused},
};

/// `POST /doing-lists/{list_id}/cards/{item_id}/comments`.
pub async fn add_comment(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "item_id");
    let form = request.form::<CardComment>(CardComment::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &file_of(&visit, &request, &id)).await);
        }
    };
    let card = card_in(&request);
    let added = answer_of_write(async {
        let own = Own(visit.member.clone());
        let body = JsonBody(form.body());
        card_thread::add_comment(visit.engine(), own, path_of(card)?, body).await
    })
    .await;
    card_answer(&engine, &visit, request, &id, added).await
}

/// `POST /doing-lists/{list_id}/cards/{item_id}/comments/{event_id}`.
pub async fn change_comment(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "item_id");
    let form = request.form::<CardComment>(CardComment::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &file_of(&visit, &request, &id)).await);
        }
    };
    let mut comment = card_in(&request);
    comment["event_id"] = json!(named(&request, "event_id"));
    let changed = answer_of_write(async {
        let own = Own(visit.member.clone());
        let body = JsonBody(form.body());
        card_thread::change_comment(visit.engine(), own, path_of(comment)?, body).await
    })
    .await;
    card_answer(&engine, &visit, request, &id, changed).await
}

/// `POST /doing-lists/{list_id}/cards/{item_id}/comments/{event_id}/delete`.
pub async fn remove_comment(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "item_id");
    let mut comment = card_in(&request);
    comment["event_id"] = json!(named(&request, "event_id"));
    let removed = answer_of_write(async {
        let own = Own(visit.member.clone());
        card_thread::remove_comment(visit.engine(), own, path_of(comment)?).await
    })
    .await;
    card_answer(&engine, &visit, request, &id, removed).await
}
