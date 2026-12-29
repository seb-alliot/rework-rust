//! What the page changes: `guild::reaction_roles` writes the menus and posts them.
use runique::{
    error,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, form::NewRow, roles, show, texts::TEXTS};
use base_discord::server_content::server;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit, render_page};
use guild_reaction_roles::{
    formulaires::{RoleMenu, free_button},
    writes,
};
use tools::{
    discord::emojis::Emojis,
    forms::htmx_forms::{
        check_action, is_from_htmx, moved_to, refused, telling_failure_in_page, telling_in_page,
        why_refused,
    },
    page::page_links::link_to,
    writing::translated_texts::{text, texts},
};

const ROW: &str = "pages/dashboard/community/_reaction_role_row.html";

/// `POST /reaction-roles/menus/add`
pub async fn publish(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match menu_in(&visit, &request).await {
        Ok(menu) => {
            let created = writes::create(&engine, &visit.member, &menu).await;
            created.map(|_| Value::Null)
        }
        Err(failure) => Err(failure),
    };
    let said = "reaction_roles_deploy_success";
    let notified = Some("api_ok_create_reaction_role_menu");
    answer(&engine, &visit, request, written, said, notified).await
}

/// `POST /reaction-roles/menus/{menu_id}/{deed}`: `change`, `republish` or `delete`.
pub async fn change_menu(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let deed = request.get_path("deed").unwrap_or_default();
    if deed != "change" {
        check_action(&request).await?;
    }
    let id = request.get_path("menu_id").unwrap_or_default();
    let member = &visit.member;
    let (written, said, notified) = match deed {
        "change" => {
            let written = match menu_in(&visit, &request).await {
                Ok(menu) => {
                    let changed = writes::change(&engine, member, id, &menu).await;
                    changed.map(|_| Value::Null)
                }
                Err(failure) => Err(failure),
            };
            (
                written,
                "reaction_roles_update_success",
                Some("api_ok_update_reaction_role_menu"),
            )
        }
        "republish" => {
            let written = writes::republish(&engine, member, id).await;
            (written, "reaction_roles_republish_success", None)
        }
        "delete" => {
            let removed = writes::remove(&engine, member, id).await;
            let written = removed.map(|()| Value::Null);
            (written, "reaction_roles_delete_success", None)
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, said, notified).await
}

/// `GET /reaction-roles/buttons/new`: one more button, after those in the form.
pub async fn new_button(
    Query(written): Query<StrMap>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Response {
    let Some(at) = free_button(&written) else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let row = NewRow::at(at, Emojis::of(visit.guild_id()), texts(TEXTS));
    render_page(request, ROW, None, "added", &row)
}

async fn menu_in(visit: &Visit, request: &Page) -> Result<Value, Failure> {
    let form = request.form::<RoleMenu>(RoleMenu::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    let server = server::server(visit.guild_id()).await.ok();
    let server = server.as_ref().and_then(|server| server.as_ref().as_ref());
    let roles = server.map(roles).unwrap_or_default();
    let mut menu = form.body(|id| {
        let role = roles.iter().find(|role| role.id == id)?;
        Some(role.name.clone())
    });
    // As it is written: the field of the form drops the spaces around it.
    let title = request.prisme.checked_data();
    if let Some(title) = title.and_then(|sent| sent.get("title")) {
        menu["title"] = json!(title);
    }
    Ok(menu)
}

/// The menus without the form of one, which say `said`, and `notified` in a
/// notification; or why it was refused, the
/// form staying open.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
    notified: Option<&str>,
) -> Result<Response, Failure> {
    let here = link_to(visit.guild_id(), PATH);
    let written = match written {
        Ok(written) => written,
        Err(failure) => return Ok(refused(&request, failure, &here).await),
    };
    // The channel is gone or closed to the bot: it couldn't post anything.
    let is_missing = written["messageStatus"] == "missing";
    let said = text(if is_missing {
        "reaction_roles_republish_failed"
    } else {
        said
    });
    if !is_from_htmx(&request.headers) {
        if is_missing {
            error!(request.notices => said);
        } else {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&here).into_response());
    }
    let page = show(engine, visit, request, &Asked::default()).await?;
    let page = if is_missing {
        telling_failure_in_page(page, &said)
    } else {
        let notified: Vec<_> = notified.map(text).into_iter().collect();
        telling_in_page(page, &said, &notified)
    };
    Ok(moved_to(page, &here))
}
