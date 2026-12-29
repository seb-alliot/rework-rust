//! What the page changes, by the routes of the site or, for what announces on Discord or
//! reads its channels, by the bot. Both wait for the agent that may hold the site.
mod pages_and_look;
mod site_state;
mod templates;
mod votes_and_forum;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::DeserializeOwned,
};

use super::{Asked, Making, PATH, reasons, show};
use base_web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, opened_page::OpenedPage};
use guild_community_site::SiteMember;
use tools::{
    answers::{
        refusal_texts::refused_saying,
        route_answers::{path_with, read_long_answer_or_why},
    },
    forms::htmx_forms::{
        accepted, check_action, is_from_htmx, moved_to, refused, with_failure_message,
    },
    page::page_links::link_to,
};

pub use pages_and_look::{
    add_page, change_comment, change_page, delete_image, new_menu_entry, order_pages, save_look,
    save_menu,
};
pub use site_state::{
    change_agent, change_state, compose, create, run_automatic, save_automatic, save_profile,
    save_settings,
};
pub use templates::{change_template, settle_template, share_template};
pub use votes_and_forum::{
    add_category, add_vote_site, change_category, change_topic, change_vote_site, delete_post,
    order_categories, order_vote_sites, settle_category, settle_vote_site,
};

/// What a write leaves of the page.
enum Then {
    /// As it was opened.
    Same,
    /// Without the dialog its address opened.
    Closed,
    /// The first tab.
    First,
    /// The gallery, on its templates.
    Gallery,
}

/// `ids`, in the order the button names.
async fn ordered(request: &Page) -> Result<Value, Failure> {
    check_action(request).await?;
    let ids = request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get("ids"));
    let ids: Vec<&str> = ids
        .map(|ids| ids.split(',').map(str::trim).collect())
        .unwrap_or_default();
    Ok(json!({ "ids": ids }))
}

/// `name` of the address, as another one holds it.
fn segment(request: &Page, name: &str) -> String {
    let value = request.get_path(name).unwrap_or_default();
    runique::urlencoding::encode(value).into_owned()
}

/// What the bot answers at `path` of the site, or why it refused.
async fn ask_site(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    let path = format!("/api/site-admin/{}{path}", visit.guild_id());
    visit
        .send_to_bot_at(method, &path, body)
        .await
        .map_err(|refusal| refused_saying(refusal, reasons::refusal_text))
}

/// What `route`, one of the site's routes, answers to the member, or why it refused; an
/// agent holding the site refuses too.
async fn ask_route<F>(
    visit: &Visit,
    route: impl FnOnce(Extension<AEngine>, SiteMember) -> F,
) -> Result<Value, Failure>
where
    F: Future<Output = Result<Response, Failure>>,
{
    let written = async {
        let Extension(engine) = visit.engine();
        let member = SiteMember::who_writes(&engine, &visit.member).await?;
        route(Extension(engine), member).await
    };
    let answer = read_long_answer_or_why::<Value>(written).await;
    answer.map_err(|refusal| refused_saying(refusal, reasons::refusal_text))
}

/// `name` of the address, as a route reads it in its own.
fn part<T: DeserializeOwned>(request: &Page, name: &str) -> Result<Path<T>, Failure> {
    path_with(name, request.get_path(name).unwrap_or_default())
}

async fn remove(visit: &Visit, path: &str) -> Result<Value, Failure> {
    ask_site(visit, Method::DELETE, path, &json!({})).await
}

/// The page stays as it is, and says what was done or why it was refused.
async fn answer_alone(visit: &Visit, request: &Page, written: Result<String, Failure>) -> Response {
    let opened = OpenedPage::of(visit, request, PATH);
    match written {
        Err(failure) => refused(request, failure, &opened.address()).await,
        Ok(said) if is_from_htmx(&request.headers) => {
            with_failure_message(StatusCode::NO_CONTENT.into_response(), &said)
        }
        Ok(said) => opened.again(request, &said).await,
    }
}

/// The page once it is `written`, which says `said`; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
    then: Then,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let here = link_to(visit.guild_id(), PATH);
    let alone = match opened.tab.as_str() {
        "" => here.clone(),
        tab => format!("{here}/{tab}"),
    };
    let (tab, asked, address) = match then {
        Then::Same => (opened.tab.as_str(), opened.asked::<Asked>(), None),
        Then::Closed => (opened.tab.as_str(), Asked::default(), Some(alone)),
        Then::First => ("", Asked::default(), Some(here)),
        Then::Gallery => (
            opened.tab.as_str(),
            Asked::of_gallery(),
            Some(format!("{alone}?gallery=1")),
        ),
    };
    if !is_from_htmx(&request.headers) {
        let Some(address) = address else {
            return Ok(opened.again(&request, said).await);
        };
        if !said.is_empty() {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&address).into_response());
    }
    let mut page = show(engine, visit, request, tab, &asked, Making::Composed).await?;
    if let Some(address) = address {
        page = moved_to(page, &address);
    }
    if !said.is_empty() {
        page = with_failure_message(page, said);
    }
    Ok(page)
}
