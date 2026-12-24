//! What the page changes. The bot ties a server and copies the roles, which it gives
//! on Discord; the rest is written here. Each route checks the rights by itself.
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, NAME, PART, PATH, StaffServerPage, load};
use base::{
    bot::relay::Refusal,
    common::web::{request::JsonBody, response::Failure},
};
use guild_core::access::Own;
use guild_staff_server::{
    formulaires::{LinkSettings, NewLink, RoleMapping},
    links, role_mappings,
};
use pages_core::dashboard::{
    integrations::say_failed_action,
    shared::{
        answers::{
            refusal_texts,
            route_answers::{path_of, path_with, read_answer_or_why},
        },
        forms::htmx_forms::{
            check_action, is_from_htmx, moved_to, refused, saved_form, saying_failed, why_refused,
            with_failure_message,
        },
        page::{
            member_visit::{OwnVisit, Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{text, text_with},
    },
};

/// The ties, beside what the form of a window asked for, which closes.
const ANSWER: &str = "pages/dashboard/integrations/_staff_servers_answer.html";

/// What a form of a window did.
struct Did {
    /// Said under the title of the page.
    shown: &'static str,
    /// Notified.
    notified: &'static str,
}

/// `POST /staff-server`: ties a server. The roles are paired and copied at once.
pub async fn link_server(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked::default();
    let form = request.form::<NewLink>(NewLink::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &here(&visit, &asked)).await);
        }
    };
    let tied = visit.send_to_bot(Method::POST, PATH, &form.body()).await;
    let did = Did {
        shown: "staff_server_linked_toast",
        notified: "api_ok_create_staff_server_link",
    };
    close_window(&engine, &visit, request, &asked, tied, did).await
}

/// `POST /staff-server/{link_id}/settings/{setting}`: written as soon as it changes.
pub async fn change_setting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked::by(&request);
    let setting = request.get_path("setting").unwrap_or_default().to_string();
    let link = request.get_path("link_id").unwrap_or_default().to_string();
    let form = request.form::<LinkSettings>(LinkSettings::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &here(&visit, &asked)).await);
        }
    };
    let Some(change) = form.changed(&setting) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let changed = read_answer_or_why::<Value>(async {
        let own = Own(visit.member.clone());
        links::change(
            visit.engine(),
            own,
            path_with("link_id", &link)?,
            JsonBody(change),
        )
        .await
    })
    .await;
    // The switch of the link shows by itself that it is saved.
    let is_whole_link = setting == "enabled";
    let why = match changed {
        Ok(_) => {
            let said = (!is_whole_link).then(|| text("staff_server_config_saved_toast"));
            return show_page_again(&engine, &visit, request, &asked, said).await;
        }
        Err(refusal) if is_whole_link => refusal_texts::refusal_text(refusal),
        Err(_) => text("staff_server_save_error"),
    };
    if !is_from_htmx(&request.headers) {
        let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
        return Ok(refused(&request, failure, &here(&visit, &asked)).await);
    }
    // Drawn again: the field shows what is still written.
    let part = drawn(&engine, &visit, request, &asked).await?;
    Ok(saying_failed(part, &why))
}

/// `POST /staff-server/{link_id}/remove`.
pub async fn remove_link(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("link_id").unwrap_or_default();
    let asked = Asked {
        link: Asked::by(&request).link.filter(|open| open != id),
    };
    let removed = read_answer_or_why::<Value>(async {
        let own = Own(visit.member.clone());
        links::remove(visit.engine(), own, path_with("link_id", id)?).await
    })
    .await;
    answer(&engine, &visit, request, &asked, removed).await
}

/// `POST /staff-server/{link_id}/mappings`.
pub async fn add_mapping(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked::by(&request);
    let form = request.form::<RoleMapping>(RoleMapping::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &here(&visit, &asked)).await);
        }
    };
    let id = request.get_path("link_id").unwrap_or_default();
    let added = read_answer_or_why::<Value>(async {
        let own = Own(visit.member.clone());
        let link = path_with("link_id", id)?;
        role_mappings::add(visit.engine(), own, link, JsonBody(form.body())).await
    })
    .await;
    let did = Did {
        shown: "staff_server_mapping_added_toast",
        notified: "api_ok_add_staff_server_role_mapping",
    };
    close_window(&engine, &visit, request, &asked, added, did).await
}

/// `POST /staff-server/{link_id}/mappings/{mapping_id}/remove`.
pub async fn remove_mapping(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked::by(&request);
    let named = json!({
        "link_id": request.get_path("link_id"),
        "mapping_id": request.get_path("mapping_id"),
    });
    let removed = read_answer_or_why::<Value>(async {
        let own = Own(visit.member.clone());
        role_mappings::remove(visit.engine(), own, path_of(named)?).await
    })
    .await;
    answer(&engine, &visit, request, &asked, removed).await
}

/// `POST /staff-server/{link_id}/sync`: copies the roles of every member.
pub async fn sync_roles(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked::by(&request);
    let id = request.get_path("link_id").unwrap_or_default();
    let path = format!("{PATH}/{}/sync", urlencoding::encode(id));
    let synced = visit.send_to_bot(Method::POST, &path, &json!({})).await;
    let said = match synced {
        Ok(synced) => text_with(
            "staff_server_sync_finished_toast",
            &[
                ("synced", &synced["synced"].to_string()),
                ("errors", &synced["errors"].to_string()),
            ],
        ),
        Err(refusal) => {
            let status = refusal.status;
            let why = if refusal.is_unanswered() {
                refusal_texts::refusal_text(refusal)
            } else {
                text("staff_server_sync_error")
            };
            let failure = Failure::refused(status, &why);
            return Ok(refused(&request, failure, &here(&visit, &asked)).await);
        }
    };
    show_page_again(&engine, &visit, request, &asked, Some(said)).await
}

/// The address of the page as `asked`.
fn here(visit: &Visit, asked: &Asked) -> String {
    format!("{}{}", link_to(visit.guild_id(), PATH), asked.query())
}

/// What the form of a window is answered: refused, the window stays as it is.
async fn close_window(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    asked: &Asked,
    written: Result<Value, Refusal>,
    did: Did,
) -> Result<Response, Failure> {
    if let Err(refusal) = written {
        let failure = Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal));
        return say_failed_action(request, failure, &here(visit, asked)).await;
    }
    let notified = text(did.notified);
    if !is_from_htmx(&request.headers) {
        return show_page_again(engine, visit, request, asked, Some(notified)).await;
    }
    let Some((_, page)) = load(engine, visit, asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let page = StaffServerPage {
        is_beside: true,
        ..page
    };
    request.context.insert(NAME, &page);
    let part = render_page(request, ANSWER, None, "said", &text(did.shown));
    Ok(with_failure_message(part, &notified))
}

async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    written: Result<Value, Refusal>,
) -> Result<Response, Failure> {
    if let Err(refusal) = written {
        let failure = Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal));
        return Ok(refused(&request, failure, &here(visit, asked)).await);
    }
    show_page_again(engine, visit, request, asked, None).await
}

/// The page as it is now, for htmx; else it is opened again.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    said: Option<String>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&here(visit, asked)).into_response());
    }
    let part = drawn(engine, visit, request, asked).await?;
    Ok(match said {
        Some(said) => with_failure_message(part, &said),
        None => saved_form(part),
    })
}

async fn drawn(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((_, page)) = load(engine, visit, asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = render_page(request, PART, None, NAME, &page);
    Ok(moved_to(part, &here(visit, asked)))
}
