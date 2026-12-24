//! What the list of the automations changes, in the database. The editor saves by
//! `/api/dashboard/guilds/{guild_id}/workflows`.
use runique::{http::request::Request as Page, prelude::*};

use super::{InAddress, PATH, show};
use base::common::web::response::Failure;
use guild_workflows as workflows;
use pages_core::dashboard::shared::{
    forms::htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
    page::{member_visit::OwnVisit, opened_page::OpenedPage},
    writing::translated_texts::{text, text_with},
};

/// `POST /triggers/{workflow_id}/{deed}`: `activate`, `pause`, `duplicate` or `remove`.
pub async fn change_workflow(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("workflow_id").unwrap_or_default();
    let member = &visit.member;
    let (written, said) = match request.get_path("deed").unwrap_or_default() {
        "activate" => (
            workflows::switch_workflow(&engine, member, id, true).await,
            None,
        ),
        "pause" => (
            workflows::switch_workflow(&engine, member, id, false).await,
            None,
        ),
        "duplicate" => {
            let named = |name: &str| text_with("wf_copy_name", &[("name", name)]);
            let written = workflows::duplicate(&engine, member, id, named).await;
            (written, Some("wf_duplicated"))
        }
        "remove" => {
            let written = workflows::delete(&engine, member, id).await;
            (written, Some("wf_deleted"))
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let said = said.map(text).unwrap_or_default();
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let page = show(&engine, &visit, request, opened.asked::<InAddress>()).await?;
    Ok(if said.is_empty() {
        page
    } else {
        with_failure_message(page, &said)
    })
}
