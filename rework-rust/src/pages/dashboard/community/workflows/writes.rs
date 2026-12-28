//! What the list of the automations changes, and what their editor saves.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_str, json},
        *,
    },
};

use super::{InAddress, PATH, show, texts::WARNING_TEXTS};
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{OwnVisit, render_page},
    opened_page::OpenedPage,
};
use guild_workflows::{
    self as workflows,
    formulaires::{SavedInEditor, Warning, save_in_editor},
};
use tools::{
    forms::htmx_forms::{
        check_action, is_from_htmx, refused, saying_also_partly, sent_field, telling_script,
        with_failure_message,
    },
    writing::translated_texts::{Texts, text, text_with, texts},
};

/// What the editor shows of a save.
const SAVED: &str = "pages/dashboard/community/workflows/_saved.html";
/// The event `editor.js` listens to once it is saved.
const SAVED_EVENT: &str = "kotbo:workflow-saved";

/// What `pages/dashboard/community/workflows/_saved.html` shows.
#[derive(Serialize)]
struct SavedPart {
    warnings: Vec<Warning>,
    text: Texts,
}

/// `POST /triggers/save`: the automation of the editor, its field `automation` as JSON.
/// Without an `id`, it is a new one.
pub async fn save_workflow(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    // Not a field of a Runique form: these take the `<` out of a name or of a message.
    let automation: Value = from_str(sent_field(&request, "automation")).unwrap_or_default();
    let id = automation.get("id").and_then(Value::as_str);
    let id = id.filter(|id| !id.is_empty()).map(str::to_string);
    let saved = save_in_editor(&engine, &visit.member, id, automation).await;
    let SavedInEditor { workflow, warnings } = match saved {
        Ok(saved) => saved,
        Err(failure) => {
            let opened = OpenedPage::of(&visit, &request, PATH);
            return Ok(refused(&request, failure, &opened.address()).await);
        }
    };
    let count = warnings.len();
    let part = SavedPart {
        warnings,
        text: texts(WARNING_TEXTS),
    };
    let part = render_page(request, SAVED, None, "saved", &part);
    let detail = json!({ "id": workflow.id, "warnings": count });
    let part = telling_script(part, None, SAVED_EVENT, &detail);
    if count == 0 {
        return Ok(part);
    }
    let said = text_with("wf_saved_with_warnings", &[("n", &count.to_string())]);
    Ok(saying_also_partly(part, &said))
}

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
