//! The lists themselves.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{answer, named, page_of};
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::Own;
use guild_doing_lists::{self as doing_lists, formulaires::ListDetails};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{check_action, leaving_for, refused, why_refused},
        page::member_visit::OwnVisit,
        writing::translated_texts::text,
    },
    staff::answers::answer_of_write,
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
    let created = answer_of_write(doing_lists::create(visit.engine(), own, JsonBody(body))).await;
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
    let changed = answer_of_write(async {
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
    let removed = answer_of_write(async {
        let own = Own(visit.member.clone());
        doing_lists::remove(visit.engine(), own, path_with("list_id", &id)?).await
    })
    .await;
    if removed.is_ok() && request.get_query("leaves").is_some() {
        return Ok(leaving_for(&request, &page_of(&visit, "")));
    }
    answer(&engine, &visit, request, "", removed).await
}
