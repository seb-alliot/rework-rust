//! What the pages of the lists change. Everything is written here: each route checks by
//! itself who may write in the lists.
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*, translation::t};

use super::{Asked, PATH, saved::BoardAnswer, show, show_card};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::doing_lists::{
        CardComment, CardDetails, CardLink, ListDetails, ListStep, NewCard,
    },
    guild::{
        access::Own,
        doing_lists::{self, card_thread, cards, steps},
    },
    pages::dashboard::{
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, leaving_for, moved_to, refused, saved, why_refused,
            },
            member_visit::{OwnVisit, Visit},
            page_links::{link_to, query_of},
            route_answers::{path_of, path_with, query_in, read_answer},
            translated_texts::text,
        },
        staff::{answers::written, planning::clock::Clock},
    },
};

/// The steps a new list starts with.
const FIRST_STEPS: [&str; 3] = ["dl_status_todo", "dl_status_doing", "dl_status_done"];

/// `POST /doing-lists`: a list, then its page.
pub async fn create_list(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let lists = page_of(&visit, "");
    let form = request.form::<ListDetails>(ListDetails::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &lists).await),
    };
    let mut body = form.body();
    body["columns"] = json!(FIRST_STEPS.map(text));
    let own = Own(visit.member.clone());
    let created = written(doing_lists::create(visit.engine(), own, JsonBody(body))).await;
    Ok(match created {
        Ok(created) => {
            let id = created["list"]["id"].as_str().unwrap_or_default();
            leaving_for(&request, &page_of(&visit, id))
        }
        Err(failure) => refused(&request, failure, &lists).await,
    })
}

/// `POST /doing-lists/{list_id}/details`: its name, its key and what it is linked to.
/// The page it was opened from is shown again.
pub async fn change_list(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "list_id");
    let form = request.form::<ListDetails>(ListDetails::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &page_of(&visit, &id)).await);
        }
    };
    let changed = written(async {
        let own = Own(visit.member.clone());
        let list = path_with("list_id", &id)?;
        doing_lists::change(visit.engine(), own, list, JsonBody(form.body())).await
    })
    .await;
    let on_board = request.get_query("on_board").is_some();
    let shown = if on_board { id.as_str() } else { "" };
    answer(&engine, &visit, request, shown, changed).await
}

/// `POST /doing-lists/{list_id}/delete`: with `?leaves=1`, its page is left.
pub async fn remove_list(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "list_id");
    let removed = written(async {
        let own = Own(visit.member.clone());
        doing_lists::remove(visit.engine(), own, path_with("list_id", &id)?).await
    })
    .await;
    if removed.is_ok() && request.get_query("leaves").is_some() {
        return Ok(leaving_for(&request, &page_of(&visit, "")));
    }
    answer(&engine, &visit, request, "", removed).await
}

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
    let added = written(async {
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
    let changed = written(async {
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
            written(async {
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
    let removed = written(async {
        let own = Own(visit.member.clone());
        let emptied = query_in(&query_of(&[("moveTo", target)]))?;
        steps::remove(visit.engine(), own, path_of(step)?, emptied).await
    })
    .await;
    answer(&engine, &visit, request, &id, removed).await
}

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
    let added = written(async {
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
    let moved = written(async {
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
    let changed = written(async {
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
    let removed = written(async {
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
    let added = written(async {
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
    let changed = written(async {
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
    let removed = written(async {
        let own = Own(visit.member.clone());
        card_thread::remove_comment(visit.engine(), own, path_of(comment)?).await
    })
    .await;
    card_answer(&engine, &visit, request, &id, removed).await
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
    let added = written(async {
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
    let removed = written(async {
        let own = Own(visit.member.clone());
        card_thread::remove_link(visit.engine(), own, path_of(link)?).await
    })
    .await;
    card_answer(&engine, &visit, request, &id, removed).await
}

fn named(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_string()
}

/// The card of the address, as the routes read it.
fn card_in(request: &Page) -> Value {
    json!({ "list_id": named(request, "list_id"), "item_id": named(request, "item_id") })
}

/// The page of a list; that of all of them when `id` is empty.
fn page_of(visit: &Visit, id: &str) -> String {
    let lists = link_to(visit.guild_id(), PATH);
    if id.is_empty() {
        lists
    } else {
        format!("{lists}/{}", urlencoding::encode(id))
    }
}

/// The page of the list of the address, the file of a card open on it.
fn file_of(visit: &Visit, request: &Page, card_id: &str) -> String {
    let list = page_of(visit, &named(request, "list_id"));
    format!("{list}{}", query_of(&[("card", card_id)]))
}

/// The page as it is now, its form closed; or why nothing was `written`.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    list_id: &str,
    written: Result<Value, Failure>,
) -> Result<Response, Failure> {
    let here = page_of(visit, list_id);
    match written {
        Err(failure) => Ok(refused(&request, failure, &here).await),
        Ok(_) if !is_from_htmx(&request.headers) => Ok(Redirect::to(&here).into_response()),
        Ok(_) => {
            let part = show(engine, visit, request, list_id, &Asked::default()).await?;
            Ok(moved_to(saved(part), &here))
        }
    }
}

/// The same for what is written in the file of the card `card_id`.
async fn card_answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    card_id: &str,
    written: Result<Value, Failure>,
) -> Result<Response, Failure> {
    let here = file_of(visit, &request, card_id);
    match written {
        Err(failure) => Ok(refused(&request, failure, &here).await),
        Ok(_) if !is_from_htmx(&request.headers) => Ok(Redirect::to(&here).into_response()),
        Ok(_) => {
            let list_id = named(&request, "list_id");
            let part = show_card(engine, visit, request, &list_id, card_id).await?;
            Ok(saved(part))
        }
    }
}
