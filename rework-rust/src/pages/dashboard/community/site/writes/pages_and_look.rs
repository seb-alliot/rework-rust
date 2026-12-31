//! The pages, their comments, the menu and the look.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{Then, accepted, answer, ask_route, ask_site, ordered, part, segment};
use crate::{PATH, saved::SiteState, tab_pages::appearance};
use base_web::{request::InAddress, response::Failure};
use dashboard_frame::visit::{
    member_visit::{OwnVisit, render_page},
    opened_page::OpenedPage,
};
use guild_community_site::{
    SiteMember,
    content::{images, page_writing},
    discussion::comments,
    formulaires::{NewSitePage, SiteLook, SiteMenu},
    state as site_state,
};
use tools::{
    answers::route_answers::read_answer,
    forms::htmx_forms::{check_action, leaving_for, refused},
    page::page_links::link_to,
    writing::translated_texts::text,
};

const MENU_ENTRY: &str = "pages/dashboard/community/_site_menu_entry.html";

/// `GET /site/menu/entry?under=`: an entry the member adds to the menu.
pub async fn new_menu_entry(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<StrMap>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let member = SiteMember::of(&engine.db, &visit.member).await?;
    let state = read_answer::<SiteState>(site_state::read(visit.engine(), member)).await;
    let Some((state, site)) = state
        .as_ref()
        .filter(|state| state.rights.manage)
        .and_then(|state| Some((state, state.site.as_ref()?)))
    else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let under = asked.get("under").map(String::as_str).unwrap_or_default();
    let added = appearance::new_entry(state, site, under, link_to(visit.guild_id(), PATH));
    Ok(render_page(request, MENU_ENTRY, None, "added", &added))
}

/// `POST /site/pages/add`: the new page is then edited.
pub async fn add_page(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let written = match accepted::<NewSitePage>(&request, NewSitePage::NAME).await {
        Ok(form) => ask_site(&visit, Method::POST, "/pages", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let made = match written {
        Ok(made) => made,
        Err(failure) => {
            let back = OpenedPage::of(&visit, &request, PATH).address();
            return Ok(refused(&request, failure, &back).await);
        }
    };
    let id = made["page"]["id"].as_str().unwrap_or_default();
    let address = link_to(visit.guild_id(), &format!("{PATH}/edit/{id}"));
    Ok(leaving_for(&request, &address))
}

/// `POST /site/pages/order/{kind}`: `ids`, the pages of the same level in their order.
pub async fn order_pages(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let kind = request.part("kind").to_string();
    let mut body = ordered(&request).await?;
    body["kind"] = json!(kind);
    let written = ask_site(&visit, Method::POST, "/pages/reorder", &body).await;
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// `POST /site/pages/{page_id}/{deed}`: `home` or `delete`.
pub async fn change_page(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = part(&request, "page_id")?;
    let (written, said) = match request.get_path("deed") {
        Some("home") => {
            let id = request.part("page_id");
            let body = json!({ "homePageId": id });
            let written = ask_site(&visit, Method::PATCH, "", &body).await;
            (written, text("ste_home_set"))
        }
        Some("delete") => {
            let removed = ask_route(&visit, |engine, member| {
                page_writing::delete(engine, member, id)
            });
            (removed.await, String::new())
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/comments/{comment_id}/{deed}`: `show`, `hide` or `delete`.
pub async fn change_comment(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/comments/{}", segment(&request, "comment_id"));
    let status = match request.get_path("deed") {
        Some("show") => Some("VISIBLE"),
        Some("hide") => Some("HIDDEN"),
        Some("delete") => None,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = match status {
        Some(status) => {
            let body = json!({ "status": status });
            ask_site(&visit, Method::PATCH, &path, &body).await
        }
        None => {
            let id = part(&request, "comment_id")?;
            ask_route(&visit, |engine, member| {
                comments::remove(engine, member, id)
            })
            .await
        }
    };
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// `POST /site/look/save`
pub async fn save_look(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<SiteLook>(&request, SiteLook::NAME).await {
        Ok(form) => ask_site(&visit, Method::PATCH, "", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_appearance_saved");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/menu/save`
pub async fn save_menu(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<SiteMenu>(&request, SiteMenu::NAME).await {
        Ok(form) => {
            let nothing = StrMap::new();
            let body = form.body(request.prisme.checked_data().unwrap_or(&nothing));
            ask_site(&visit, Method::PATCH, "", &body).await
        }
        Err(failure) => Err(failure),
    };
    let said = text("ste_nav_saved");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/images/{image_id}/delete`
pub async fn delete_image(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = part(&request, "image_id")?;
    let written = ask_route(&visit, |engine, member| {
        images::writing::remove(engine, member, id)
    })
    .await;
    answer(&engine, &visit, request, written, "", Then::Same).await
}
