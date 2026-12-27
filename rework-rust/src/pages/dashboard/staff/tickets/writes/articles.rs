//! The articles of the knowledge base.
use runique::{http::request::Request as Page, prelude::*};

use super::{Done, NEW, answer};
use crate::macros::articles;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, named},
    visit::member_visit::Visit,
};
use guild_tickets::{self as tickets, formulaires::ArticleDetails};
use tools::{answers::route_answers::path_with, forms::htmx_forms::check_action};

/// `POST /tickets/articles/{article_id}`: `new` for one more.
pub async fn save_article(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<ArticleDetails>(ArticleDetails::NAME);
        let id = named(&request, "article_id");
        let id = Some(id.as_str()).filter(|id| *id != NEW);
        let member = &visit.member;
        answer_of_write(tickets::setup::articles::save_sent(
            &engine, member, id, form, &request,
        ))
        .await?;
        let said = id.map_or("kbl_created", |_| "kbl_updated");
        Ok(Done::saying(said).closing("article"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/articles/{article_id}/switch/{state}`: `on` or `off`.
pub async fn switch_article(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "article_id");
    let body = articles::switched(named(&request, "state") == "on");
    let switched = answer_of_write(async {
        let (each, member) = (path_with("article_id", &id)?, visit.member.clone());
        tickets::setup::articles::change(visit.engine(), member, each, JsonBody(body)).await
    })
    .await;
    let done = switched.map(|_| Done::quietly().closing("article"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/articles/{article_id}/copy`.
pub async fn copy_article(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "article_id");
    let Some(body) = articles::copied(&visit, &id).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let member = visit.member.clone();
    let copied = answer_of_write(async {
        tickets::setup::articles::add(visit.engine(), member, JsonBody(body)).await
    })
    .await;
    let done = copied.map(|_| Done::saying("kbl_duplicated").closing("article"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/articles/{article_id}/delete`.
pub async fn remove_article(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "article_id");
    let removed = answer_of_write(async {
        let each = path_with("article_id", &id)?;
        tickets::setup::articles::remove(visit.engine(), visit.member.clone(), each).await
    })
    .await;
    let done = removed.map(|_| Done::saying("kbl_deleted").closing("article"));
    answer(&engine, &visit, request, done).await
}
