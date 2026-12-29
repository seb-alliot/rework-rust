//! What the page changes.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{Asked, address_of, is_invite_code, show, tab_named};

use base_web::response::Failure;
use dashboard_frame::{
    moderation::answers::from_bot,
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::access::Own;
use guild_members::{
    formulaires::{InviteSource, SuspendedInviter},
    invites::{
        invitation_links, invitations,
        purges::{self, Purged},
    },
};
use tools::{
    answers::route_answers::{path_with, read_answer_or_why},
    forms::htmx_forms::{
        check_action, is_from_htmx, moved_to, refused, saying_for_information, why_refused,
        with_failure_message,
    },
    writing::translated_texts::{text, text_with},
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
            named.map(|_| said)
        }
        Some(change @ ("suspend" | "restore")) => {
            let is_suspended = change == "suspend";
            invitation_links::suspend(&engine, &visit.member, &code, is_suspended)
                .await
                .map(|_| {
                    text(if is_suspended {
                        "iv_invite_suspended"
                    } else {
                        "iv_invite_restored"
                    })
                })
        }
        Some("purge") => purges::purge_link(&engine, &visit.member, &code)
            .await
            .map(|purged| purge_said("iv_purge_done", purged)),
        Some("delete") => invitation_links::remove(&engine, &visit.member, &code)
            .await
            .map(|_| text("iv_invite_deleted")),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    match changed {
        Ok(said) => show_page_again(&engine, &visit, request, tab, asked, &said).await,
        Err(why) => refuse(&visit, &request, tab, &asked, why).await,
    }
}

/// How many members a purge removed.
fn purge_said(name: &str, purged: Purged) -> String {
    text_with(name, &[("count", &purged.purged_count.to_string())])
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
    let changed = match request.get_path("change") {
        Some("purge") => purges::purge_inviter(&engine, &visit.member, &user_id)
            .await
            .map(|purged| purge_said("iv_cascade_done", purged)),
        Some("restore") => read_answer_or_why::<Value>(async {
            let path = path_with("user_id", &user_id)?;
            let member = Own(visit.member.clone());
            invitations::restore_inviter(visit.engine(), member, path).await
        })
        .await
        .map(|_| text("iv_inviter_restored"))
        .map_err(from_bot),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    match changed {
        Ok(said) => show_page_again(&engine, &visit, request, tab, asked, &said).await,
        Err(why) => refuse(&visit, &request, tab, &asked, why).await,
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
    let suspended = purges::suspend_inviter(&engine, &visit.member, &form.body()).await;
    let purged = match suspended {
        Ok((_, purged)) => purged,
        Err(why) => return refuse(&visit, &request, tab, &asked, why).await,
    };
    let said = text("iv_inviter_suspended");
    let Some(purged) = purged else {
        return show_page_again(&engine, &visit, request, tab, asked, &said).await;
    };
    let said = format!("{said} {}", purge_said("iv_cascade_purge_toast", purged));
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
