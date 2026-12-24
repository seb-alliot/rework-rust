//! What the page changes. The bot removes from Discord the links and those they
//! brought; the rest is only in the database.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, address_of, is_invite_code, show, tab_named};
use base::{bot::relay::Refusal, common::web::response::Failure};
use guild_core::access::Own;
use guild_members::{
    formulaires::{InviteSource, SuspendedInviter},
    invites::{invitation_links, invitations},
};
use pages_core::dashboard::{
    moderation::answers::from_bot,
    shared::{
        answers::route_answers::{path_with, read_answer_or_why},
        forms::htmx_forms::{
            check_action, is_from_htmx, moved_to, refused, saying_for_information, why_refused,
            with_failure_message,
        },
        page::member_visit::{OwnVisit, Visit},
        writing::translated_texts::{text, text_with},
    },
};

type AskedPage = Query<Vec<(String, String)>>;

/// The tab a button was in, and what its page asked for.
fn page_asked(Query(pairs): AskedPage) -> (&'static str, Asked) {
    let asked = Asked(pairs);
    let tab = tab_named(asked.one("tab").unwrap_or_default());
    (tab, Asked(asked.kept(&["tab"])))
}

/// `POST /invitations/links/{code}/{change}`: `source`, `suspend`, `restore`,
/// `purge` or `delete`.
pub async fn change_link(
    Extension(engine): Extension<AEngine>,
    asked: AskedPage,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    // The source is the field of a form of its own, which checks its token.
    if request.get_path("change") != Some("source") {
        check_action(&request).await?;
    }
    let (tab, mut asked) = page_asked(asked);
    let code = request.get_path("code").unwrap_or_default().to_string();
    if !is_invite_code(&code) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let changed = match request.get_path("change") {
        Some("source") => {
            let form = request.form::<InviteSource>(InviteSource::NAME);
            let form = match ValidationForm::try_form(form, &request).await {
                Ok(form) => form.into_form(),
                Err(form) => {
                    let why = why_refused(form.forms());
                    return refuse(&visit, &request, tab, &asked, why).await;
                }
            };
            let name = form.name();
            let said = match &name {
                _ if asked.one("invite").is_some() => text("d7_inv_source_saved"),
                Some(name) => text_with("iv_source_saved", &[("name", name)]),
                None => text("iv_source_removed"),
            };
            let named = invitation_links::name_source(&engine, &visit.member, &code, name).await;
            // The field it was written in is closed.
            asked.0.retain(|(name, _)| name != "source");
            named.map(|()| said)
        }
        Some(change @ ("suspend" | "restore")) => {
            let is_suspended = change == "suspend";
            invitation_links::suspend(&engine, &visit.member, &code, is_suspended)
                .await
                .map(|()| {
                    text(if is_suspended {
                        "iv_invite_suspended"
                    } else {
                        "iv_invite_restored"
                    })
                })
        }
        Some("purge") => {
            let path = format!("/invitations/{code}/purge");
            let purged = visit.send_to_bot(Method::POST, &path, &json!({})).await;
            purged
                .map(|answer| purge_said("iv_purge_done", &answer))
                .map_err(from_bot)
        }
        Some("delete") => {
            let path = format!("/invitations/{code}");
            let deleted = visit.send_to_bot(Method::DELETE, &path, &json!({})).await;
            deleted.map(|_| text("iv_invite_deleted")).map_err(from_bot)
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    match changed {
        Ok(said) => show_page_again(&engine, &visit, request, tab, asked, &said).await,
        Err(why) => refuse(&visit, &request, tab, &asked, why).await,
    }
}

/// How many members a purge removed.
fn purge_said(name: &str, answer: &Value) -> String {
    let count = answer["purgedCount"].as_i64().unwrap_or_default();
    text_with(name, &[("count", &count.to_string())])
}

/// `POST /invitations/inviters/{user_id}/{change}`: `purge` or `restore`.
pub async fn change_inviter(
    Extension(engine): Extension<AEngine>,
    asked: AskedPage,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (tab, asked) = page_asked(asked);
    let user_id = request.get_path("user_id").unwrap_or_default().to_string();
    let changed: Result<String, Refusal> = match request.get_path("change") {
        Some("purge") => {
            let path = format!(
                "/invitations/inviters/{}/purge",
                urlencoding::encode(&user_id)
            );
            let purged = visit.send_to_bot(Method::POST, &path, &json!({})).await;
            purged.map(|answer| purge_said("iv_cascade_done", &answer))
        }
        Some("restore") => read_answer_or_why::<Value>(async {
            let path = path_with("user_id", &user_id)?;
            let member = Own(visit.member.clone());
            invitations::restore_inviter(visit.engine(), member, path).await
        })
        .await
        .map(|_| text("iv_inviter_restored")),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    match changed {
        Ok(said) => show_page_again(&engine, &visit, request, tab, asked, &said).await,
        Err(refusal) => refuse(&visit, &request, tab, &asked, from_bot(refusal)).await,
    }
}

/// `POST /invitations/inviters/suspend`: a member may no longer bring anyone.
pub async fn suspend_inviter(
    Extension(engine): Extension<AEngine>,
    asked: AskedPage,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (_, asked) = page_asked(asked);
    let tab = "suspensions";
    let form = request.form::<SuspendedInviter>(SuspendedInviter::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(&engine, &visit, request, tab, asked, Some(form)).await,
    };
    let path = "/invitations/suspended-inviters";
    let answer = match visit.send_to_bot(Method::POST, path, &form.body()).await {
        Ok(answer) => answer,
        Err(refusal) => {
            return refuse(&visit, &request, tab, &asked, from_bot(refusal)).await;
        }
    };
    let said = text("iv_inviter_suspended");
    let purge = &answer["cascade"];
    if purge.is_null() {
        return show_page_again(&engine, &visit, request, tab, asked, &said).await;
    }
    let said = format!("{said} {}", purge_said("iv_cascade_purge_toast", purge));
    if !is_from_htmx(&request.headers) {
        return show_page_again(&engine, &visit, request, tab, asked, &said).await;
    }
    let part = show(&engine, &visit, request, tab, asked, None).await?;
    Ok(saying_for_information(part, &said))
}

async fn refuse(
    visit: &Visit,
    request: &Page,
    tab: &str,
    asked: &Asked,
    why: Failure,
) -> Result<Response, Failure> {
    let page = asked.with(&address_of(visit.guild_id(), tab), &[]);
    Ok(refused(request, why, &page).await)
}

/// The page once it is written, as `asked`, saying `said`.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: &str,
    asked: Asked,
    said: &str,
) -> Result<Response, Failure> {
    let page = asked.with(&address_of(visit.guild_id(), tab), &[]);
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said.to_string());
        return Ok(Redirect::to(&page).into_response());
    }
    let part = show(engine, visit, request, tab, asked, None).await?;
    Ok(with_failure_message(moved_to(part, &page), said))
}
