//! What the page changes. The bot keeps the lock an agent may hold on the site, and
//! what it serves of it: every write is its own, but the member's card.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, Making, PATH, appearance, reasons, saved::SiteState, show};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::community_site::{
        AutomaticSite, ForumCategoryCard, NewSite, NewSitePage, SharedTemplate, SiteLook, SiteMenu,
        SiteSettings, StaffCard, VoteSiteCard,
    },
    guild::community_site::{SiteMember, staff_profile, state as site_state},
    pages::dashboard::shared::{
        htmx_forms::{
            check_action, is_from_htmx, leaving_for, moved_to, refused, saying, why_refused,
        },
        member_visit::{OwnVisit, Visit, render_page},
        opened_page::OpenedPage,
        page_links::link_to,
        route_answers::{read_answer, read_answer_or_why},
        translated_texts::{text, text_with},
    },
};

const MENU_ENTRY: &str = "pages/dashboard/community/_site_menu_entry.html";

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

/// `POST /site/instant`: the site composed from the server. When it can't be, the
/// member makes it.
pub async fn compose(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let composed = ask_site(&visit, Method::POST, "/instant", &json!({})).await;
    let making = match composed {
        Ok(_) => Making::Composed,
        Err(_) => Making::ByHand,
    };
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    }
    show(&engine, &visit, request, "", &Asked::default(), making).await
}

/// `POST /site/new`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<NewSite>(&request, NewSite::NAME).await {
        Ok(form) => ask_site(&visit, Method::POST, "", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_created_toast");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/state/{deed}`: `online`, `offline`, `later` for the offer of the gallery,
/// or `delete`.
pub async fn change_state(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (method, body, said, then) = match request.get_path("deed") {
        Some("online") => (
            Method::PATCH,
            json!({ "published": true }),
            text("ste_site_online_toast"),
            Then::Same,
        ),
        Some("offline") => (
            Method::PATCH,
            json!({ "published": false }),
            text("ste_site_offline_toast"),
            Then::Same,
        ),
        Some("later") => (
            Method::PATCH,
            json!({ "settings": { "templatePromptDismissed": true } }),
            String::new(),
            Then::Same,
        ),
        Some("delete") => (
            Method::DELETE,
            json!({}),
            text("ste_site_deleted"),
            Then::First,
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_site(&visit, method, "", &body).await;
    answer(&engine, &visit, request, written, &said, then).await
}

/// `POST /site/profile`: the member's card on the team page.
pub async fn save_profile(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<StaffCard>(&request, StaffCard::NAME).await {
        Ok(form) => {
            let member = SiteMember::of(&engine.db, &visit.member).await?;
            let write = staff_profile::write(visit.engine(), member, JsonBody(form.body()));
            read_answer_or_why::<Value>(write)
                .await
                .map_err(|refusal| Failure::refused(refusal.status, &reasons::why(refusal)))
        }
        Err(failure) => Err(failure),
    };
    let said = text("ste_profile_saved");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/agent/{deed}`: `interrupt` or `allow`. The script of the banner then
/// reads what the agent does.
pub async fn change_agent(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (path, said) = match request.get_path("deed") {
        Some("interrupt") => ("/agent/interrupt", "ste_agent_interrupted_toast"),
        Some("allow") => ("/agent/allow", "ste_agent_allowed_toast"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_site(&visit, Method::POST, path, &json!({})).await;
    Ok(answer_alone(&visit, &request, written.map(|_| text(said))).await)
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
    let kind = request.get_path("kind").unwrap_or_default().to_string();
    let more = json!({ "kind": kind });
    order(&engine, &visit, request, "/pages/reorder", more).await
}

/// `POST /site/pages/{page_id}/{deed}`: `home` or `delete`.
pub async fn change_page(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = segment(&request, "page_id");
    let (written, said) = match request.get_path("deed") {
        Some("home") => {
            let id = request.get_path("page_id").unwrap_or_default();
            let body = json!({ "homePageId": id });
            let written = ask_site(&visit, Method::PATCH, "", &body).await;
            (written, text("ste_home_set"))
        }
        Some("delete") => (remove(&visit, &format!("/pages/{id}")).await, String::new()),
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
        None => remove(&visit, &path).await,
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

/// `POST /site/settings/save`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<SiteSettings>(&request, SiteSettings::NAME).await {
        Ok(form) => ask_site(&visit, Method::PATCH, "", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_settings_saved");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/auto/save`
pub async fn save_automatic(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<AutomaticSite>(&request, AutomaticSite::NAME).await {
        Ok(form) => ask_site(&visit, Method::PATCH, "", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_settings_saved");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/auto/run/{deed}`: `weekly` publishes the summary of the week,
/// `module-pages` makes the pages of the modules that have none.
pub async fn run_automatic(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = match request.get_path("deed") {
        Some("weekly") => "/auto/weekly",
        Some("module-pages") => "/auto/module-pages",
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_site(&visit, Method::POST, path, &json!({})).await;
    let created = written
        .as_ref()
        .ok()
        .and_then(|made| made["created"].as_i64());
    let said = match created {
        _ if path == "/auto/weekly" => text("ste_auto_weekly_done"),
        Some(created) if created > 0 => {
            text_with("ste_auto_modules_done", &[("count", &created.to_string())])
        }
        _ => text("ste_auto_modules_none"),
    };
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/votes/add`
pub async fn add_vote_site(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    save_vote_site(&engine, &visit, request, Method::POST, "/votes").await
}

/// `POST /site/votes/{vote_id}/change`
pub async fn change_vote_site(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("/votes/{}", segment(&request, "vote_id"));
    save_vote_site(&engine, &visit, request, Method::PATCH, &path).await
}

async fn save_vote_site(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    method: Method,
    path: &str,
) -> Result<Response, Failure> {
    let written = match accepted::<VoteSiteCard>(&request, VoteSiteCard::NAME).await {
        Ok(form) => ask_site(visit, method, path, &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_votes_saved");
    answer(engine, visit, request, written, &said, Then::Closed).await
}

/// `POST /site/votes/order`: `ids`, the vote sites in their order.
pub async fn order_vote_sites(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    order(&engine, &visit, request, "/votes/reorder", json!({})).await
}

/// `POST /site/votes/{vote_id}/{deed}`: `on`, `off`, `secret` for a new one, or `delete`.
pub async fn settle_vote_site(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/votes/{}", segment(&request, "vote_id"));
    let written = match request.get_path("deed") {
        Some(deed @ ("on" | "off")) => {
            let body = json!({ "enabled": deed == "on" });
            ask_site(&visit, Method::PATCH, &path, &body).await
        }
        Some("secret") => {
            let path = format!("{path}/secret");
            ask_site(&visit, Method::POST, &path, &json!({})).await
        }
        Some("delete") => remove(&visit, &path).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// `POST /site/forum/categories/add`
pub async fn add_category(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    save_category(&engine, &visit, request, None).await
}

/// `POST /site/forum/categories/{category_id}/change`
pub async fn change_category(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = segment(&request, "category_id");
    save_category(&engine, &visit, request, Some(id)).await
}

async fn save_category(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    edited: Option<String>,
) -> Result<Response, Failure> {
    let mut said = "ste_forum_saved";
    let written = match accepted::<ForumCategoryCard>(&request, ForumCategoryCard::NAME).await {
        Ok(form) => {
            // A new mirror starts by taking the recent threads of its channel.
            if edited.is_none() && form.is_mirror() {
                said = "ste_forum_saved_mirror";
            }
            let (method, path) = match edited {
                Some(id) => (Method::PATCH, format!("/forum/categories/{id}")),
                None => (Method::POST, "/forum/categories".to_string()),
            };
            ask_site(visit, method, &path, &form.body()).await
        }
        Err(failure) => Err(failure),
    };
    answer(engine, visit, request, written, &text(said), Then::Closed).await
}

/// `POST /site/forum/categories/order`: `ids`, the categories in their order.
pub async fn order_categories(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = "/forum/categories/reorder";
    order(&engine, &visit, request, path, json!({})).await
}

/// `POST /site/forum/categories/{category_id}/{deed}`: `import` takes the threads of its
/// channel again; `delete`.
pub async fn settle_category(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/forum/categories/{}", segment(&request, "category_id"));
    let (written, said) = match request.get_path("deed") {
        Some("import") => {
            let path = format!("{path}/import");
            let written = ask_site(&visit, Method::POST, &path, &json!({})).await;
            let imported = written
                .as_ref()
                .ok()
                .and_then(|made| made["imported"].as_i64());
            let count = imported.unwrap_or_default().to_string();
            (
                written,
                text_with("ste_forum_imported", &[("count", &count)]),
            )
        }
        Some("delete") => (remove(&visit, &path).await, String::new()),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/forum/topics/{topic_id}/{deed}`: `pin`, `unpin`, `lock` or `unlock`.
pub async fn change_topic(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let flags = match request.get_path("deed") {
        Some(deed @ ("pin" | "unpin")) => json!({ "pinned": deed == "pin" }),
        Some(deed @ ("lock" | "unlock")) => json!({ "locked": deed == "lock" }),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let path = format!("/forum/topics/{}/flags", segment(&request, "topic_id"));
    let written = ask_site(&visit, Method::POST, &path, &flags).await;
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// `POST /site/forum/posts/{post_id}/delete`
pub async fn delete_post(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/forum/posts/{}", segment(&request, "post_id"));
    let written = remove(&visit, &path).await;
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// `POST /site/templates/share`
pub async fn share_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<SharedTemplate>(&request, SharedTemplate::NAME).await {
        Ok(form) => ask_site(&visit, Method::POST, "/templates", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_gal_shared");
    answer(&engine, &visit, request, written, &said, Then::Gallery).await
}

/// `POST /site/templates/applied/{deed}`: `keep` the template applied last, or `undo` it.
pub async fn settle_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (path, said) = match request.get_path("deed") {
        Some("keep") => ("/templates/keep", String::new()),
        Some("undo") => ("/templates/undo", text("ste_gal_undone")),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_site(&visit, Method::POST, path, &json!({})).await;
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/templates/{template_id}/{deed}`: `apply`, `report` or `delete`.
pub async fn change_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/templates/{}", segment(&request, "template_id"));
    let (written, said, then) = match request.get_path("deed") {
        Some("apply") => {
            let path = format!("{path}/apply");
            let written = ask_site(&visit, Method::POST, &path, &json!({})).await;
            let pages = written
                .as_ref()
                .ok()
                .and_then(|made| made["pages"].as_i64());
            let count = pages.unwrap_or_default().to_string();
            let said = text_with("ste_gal_applied", &[("count", &count)]);
            (written, said, Then::Closed)
        }
        Some("report") => {
            let path = format!("{path}/report");
            let written = ask_site(&visit, Method::POST, &path, &json!({})).await;
            let written = written.map(|_| text("ste_gal_reported"));
            return Ok(answer_alone(&visit, &request, written).await);
        }
        Some("delete") => (remove(&visit, &path).await, String::new(), Then::Same),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, &said, then).await
}

/// `POST /site/images/{image_id}/delete`
pub async fn delete_image(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/assets/{}", segment(&request, "image_id"));
    let written = remove(&visit, &path).await;
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// Has the bot put in order what the button names, with what `body` says of it.
async fn order(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    path: &str,
    mut body: Value,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let ids = request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get("ids"));
    let ids: Vec<&str> = ids
        .map(|ids| ids.split(',').map(str::trim).collect())
        .unwrap_or_default();
    body["ids"] = json!(ids);
    let written = ask_site(visit, Method::POST, path, &body).await;
    answer(engine, visit, request, written, "", Then::Same).await
}

/// The form `F` as it was sent, or why it is refused.
async fn accepted<F: RuniqueForm>(request: &Page, name: &'static str) -> Result<F, Failure> {
    match ValidationForm::try_form(request.form::<F>(name), request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// `name` of the address, as another one holds it.
fn segment(request: &Page, name: &str) -> String {
    let value = request.get_path(name).unwrap_or_default();
    urlencoding::encode(value).into_owned()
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
        .map_err(|refusal| Failure::refused(refusal.status, &reasons::why(refusal)))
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
            saying(StatusCode::NO_CONTENT.into_response(), &said)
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
        page = saying(page, said);
    }
    Ok(page)
}
