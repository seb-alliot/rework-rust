//! The steps of a list.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{answer, named, page_of};
use crate::saved::BoardAnswer;
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::Own;
use guild_doing_lists::{self as doing_lists, formulaires::ListStep, steps};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::{path_of, path_with, query_in, read_answer},
        forms::htmx_forms::{check_action, refused, why_refused},
        page::{member_visit::OwnVisit, page_links::query_of},
    },
    staff::answers::answer_of_write,
};

/// `POST /doing-lists/{list_id}/steps`: a step more, after the others.
pub async fn add_step(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "list_id");
    let form = request.form::<ListStep>(ListStep::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &page_of(&visit, &id)).await);
        }
    };
    let added = answer_of_write(async {
        let own = Own(visit.member.clone());
        let list = path_with("list_id", &id)?;
        steps::add(visit.engine(), own, list, JsonBody(form.body())).await
    })
    .await;
    answer(&engine, &visit, request, &id, added).await
}

/// `POST /doing-lists/{list_id}/steps/{column_id}`.
pub async fn change_step(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "list_id");
    let form = request.form::<ListStep>(ListStep::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &page_of(&visit, &id)).await);
        }
    };
    let step = json!({ "list_id": id, "column_id": named(&request, "column_id") });
    let changed = answer_of_write(async {
        let own = Own(visit.member.clone());
        steps::change(visit.engine(), own, path_of(step)?, JsonBody(form.body())).await
    })
    .await;
    answer(&engine, &visit, request, &id, changed).await
}

/// `POST /doing-lists/{list_id}/steps/{column_id}/to/{place}`: its place among the
/// others, from 0.
pub async fn move_step(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "list_id");
    let step = named(&request, "column_id");
    let place = request.get_path("place").unwrap_or_default();
    let place = place.parse::<usize>().unwrap_or(usize::MAX);
    let board = read_answer::<BoardAnswer>(async {
        let list = path_with("list_id", &id)?;
        doing_lists::read_one(visit.engine(), visit.member.clone(), list).await
    })
    .await;
    let mut columns = board.map(|board| board.columns).unwrap_or_default();
    columns.sort_by_key(|column| column.position);
    let mut ids: Vec<String> = columns.into_iter().map(|column| column.id).collect();
    let moved = match ids.iter().position(|known| *known == step) {
        Some(at) => {
            let step = ids.remove(at);
            ids.insert(place.min(ids.len()), step);
            answer_of_write(async {
                let own = Own(visit.member.clone());
                let list = path_with("list_id", &id)?;
                let body = JsonBody(json!({ "ids": ids }));
                steps::reorder(visit.engine(), own, list, body).await
            })
            .await
        }
        None => Err(Failure::refused(
            StatusCode::NOT_FOUND,
            &t("api.list_step_not_found"),
        )),
    };
    answer(&engine, &visit, request, &id, moved).await
}

/// `POST /doing-lists/{list_id}/steps/{column_id}/delete?moveTo=`: its cards go to
/// another step.
pub async fn remove_step(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "list_id");
    let step = json!({ "list_id": id, "column_id": named(&request, "column_id") });
    let target = request.get_query("moveTo").unwrap_or_default();
    let removed = answer_of_write(async {
        let own = Own(visit.member.clone());
        let emptied = query_in(&query_of(&[("moveTo", target)]))?;
        steps::remove(visit.engine(), own, path_of(step)?, emptied).await
    })
    .await;
    answer(&engine, &visit, request, &id, removed).await
}
