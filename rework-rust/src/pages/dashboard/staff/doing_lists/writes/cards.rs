//! The cards and what links them.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{answer, card_answer, card_in, file_of, named, page_of};
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::Own;
use guild_doing_lists::{
    card_thread, cards,
    formulaires::{CardDetails, CardLink, NewCard},
};
use page_planning::clock::Clock;
use pages_core::dashboard::{
    shared::{
        answers::route_answers::{path_of, path_with},
        forms::htmx_forms::{check_action, is_from_htmx, refused, why_refused},
        page::member_visit::OwnVisit,
    },
    staff::answers::answer_of_write,
};

/// `POST /doing-lists/{list_id}/cards`: a card, under the step it is added to; or a
/// subtask, in the file of its parent.
pub async fn add_card(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "list_id");
    let form = request.form::<NewCard>(NewCard::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &page_of(&visit, &id)).await);
        }
    };
    let body = form.body();
    let parent = body["parentId"].as_str().map(str::to_string);
    let added = answer_of_write(async {
        let own = Own(visit.member.clone());
        let list = path_with("list_id", &id)?;
        cards::add(visit.engine(), own, list, JsonBody(body)).await
    })
    .await;
    match parent {
        Some(parent) => card_answer(&engine, &visit, request, &parent, added).await,
        None => answer(&engine, &visit, request, &id, added).await,
    }
}

/// `POST /doing-lists/{list_id}/cards/{item_id}/to/{column_id}`: at the end of the
/// step, or at the place `?index=`.
pub async fn move_card(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "list_id");
    let mut to = json!({ "columnId": named(&request, "column_id") });
    let index = request.get_query("index").unwrap_or_default();
    if let Ok(index) = index.parse::<i64>() {
        to["index"] = json!(index);
    }
    let card = card_in(&request);
    let moved = answer_of_write(async {
        let own = Own(visit.member.clone());
        cards::change(visit.engine(), own, path_of(card)?, JsonBody(to)).await
    })
    .await;
    answer(&engine, &visit, request, &id, moved).await
}

/// `POST /doing-lists/{list_id}/cards/{item_id}`: what changed in its file.
pub async fn change_card(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "item_id");
    let form = request.form::<CardDetails>(CardDetails::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &file_of(&visit, &request, &id)).await);
        }
    };
    let clock = Clock {
        zone: visit.timezone(&engine).await?,
        now: Utc::now(),
    };
    let body = form.body(|written| clock.instant(written));
    let card = card_in(&request);
    let changed = answer_of_write(async {
        let own = Own(visit.member.clone());
        cards::change(visit.engine(), own, path_of(card)?, JsonBody(body)).await
    })
    .await;
    card_answer(&engine, &visit, request, &id, changed).await
}

/// `POST /doing-lists/{list_id}/cards/{item_id}/delete`. The file closes, and the
/// board is read again then.
pub async fn remove_card(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let here = page_of(&visit, &named(&request, "list_id"));
    let card = card_in(&request);
    let removed = answer_of_write(async {
        let own = Own(visit.member.clone());
        cards::remove(visit.engine(), own, path_of(card)?).await
    })
    .await;
    Ok(match removed {
        Err(failure) => refused(&request, failure, &here).await,
        Ok(_) if is_from_htmx(&request.headers) => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => Redirect::to(&here).into_response(),
    })
}

/// `POST /doing-lists/{list_id}/cards/{item_id}/links`.
pub async fn add_link(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "item_id");
    let form = request.form::<CardLink>(CardLink::NAME);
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
        card_thread::add_link(visit.engine(), own, path_of(card)?, body).await
    })
    .await;
    card_answer(&engine, &visit, request, &id, added).await
}

/// `POST /doing-lists/{list_id}/cards/{item_id}/links/{link_id}/delete`.
pub async fn remove_link(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "item_id");
    let mut link = card_in(&request);
    link["link_id"] = json!(named(&request, "link_id"));
    let removed = answer_of_write(async {
        let own = Own(visit.member.clone());
        card_thread::remove_link(visit.engine(), own, path_of(link)?).await
    })
    .await;
    card_answer(&engine, &visit, request, &id, removed).await
}
