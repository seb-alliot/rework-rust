//! What the page has the bot change, which checks the rights by itself.
use runique::prelude::serde_json::json;
use runique::{http::request::Request as Page, prelude::*};

use super::{Answer, Invite, LinkedChannelsPage, NAME, PART, PATH, WINDOW_TEXTS, load};
use crate::{
    bot::relay::Refusal,
    common::response::Failure,
    formulaires::linked_channels::{
        LinkContent, LinkSwitch, MemberSettings, NewChannelLink, NewMember,
    },
    pages::dashboard::{
        integrations::say_failed_action,
        shared::{
            htmx_forms::{check_action, is_from_htmx, refused, saved, saying, why_refused},
            member_visit::{OwnVisit, Visit, render_page},
            page_links::link_to,
            refusal_texts,
            translated_texts::{text, texts},
        },
    },
};

/// The list, beside what the form of a window asked for.
const ANSWER: &str = "pages/dashboard/integrations/_linked_channels_answer.html";
/// The invitation of a link, where its button was.
const INVITATION: &str = "pages/dashboard/integrations/_link_invitation.html";

/// `POST /channel-links`: links the channels, and creates those that were asked for.
pub async fn tie(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = match sent::<NewChannelLink>(&request, NewChannelLink::NAME).await {
        Ok(form) => form,
        Err(failure) => return back(&visit, &request, failure).await,
    };
    let path = format!("{PATH}/direct");
    let tied = match visit.send_to_bot(Method::POST, &path, &form.body()).await {
        Ok(tied) => tied,
        Err(refusal) => return say_failed_action(request, told(refusal), &here(&visit)).await,
    };
    let server_invite = tied["serverInviteUrl"].as_str().map(str::to_string);
    let answer = Answer {
        said: Some(text("channel_links_created_toast")),
        // It stays open for the member to copy the invitation.
        closes_window: server_invite.is_none(),
        server_invite,
        ..Answer::default()
    };
    let said = text("api_ok_create_direct_channel_link");
    answered(&engine, &visit, request, answer, &said).await
}

/// `POST /channel-links/{link_id}`: its name and what goes through it.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = match sent::<LinkContent>(&request, LinkContent::NAME).await {
        Ok(form) => form,
        Err(failure) => return back(&visit, &request, failure).await,
    };
    let path = path_of(&request, "");
    if let Err(refusal) = visit.send_to_bot(Method::PATCH, &path, &form.body()).await {
        return say_failed_action(request, told(refusal), &here(&visit)).await;
    }
    let answer = Answer {
        said: Some(text("channel_links_config_updated_toast")),
        closes_window: true,
        ..Answer::default()
    };
    let said = text("api_ok_update_channel_link");
    answered(&engine, &visit, request, answer, &said).await
}

/// `POST /channel-links/{link_id}/switch`.
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = match sent::<LinkSwitch>(&request, LinkSwitch::NAME).await {
        Ok(form) => form,
        Err(failure) => return back(&visit, &request, failure).await,
    };
    let path = path_of(&request, "");
    if let Err(refusal) = visit.send_to_bot(Method::PATCH, &path, &form.body()).await {
        return back(&visit, &request, told(refusal)).await;
    }
    let said = text("api_ok_update_channel_link");
    listed(&engine, &visit, request, Some(&said)).await
}

/// `POST /channel-links/{link_id}/remove`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = path_of(&request, "");
    if let Err(refusal) = visit.send_to_bot(Method::DELETE, &path, &json!({})).await {
        return back(&visit, &request, told(refusal)).await;
    }
    listed(&engine, &visit, request, None).await
}

/// `POST /channel-links/{link_id}/invite`: an invitation to this server, that the bot
/// writes in the description of the channels.
pub async fn invite(OwnVisit(visit): OwnVisit, mut request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = path_of(&request, "/invite");
    let made = visit.send_to_bot(Method::POST, &path, &json!({})).await;
    let made = match made {
        Err(refusal) if refusal.is_unanswered() => {
            return back(&visit, &request, told(refusal)).await;
        }
        made => made,
    };
    let made = made.ok().and_then(|made| {
        Some(Invite {
            url: made["inviteUrl"].as_str()?.to_string(),
            is_in_topics: made["topicUpdated"] == true,
        })
    });
    let Some(made) = made else {
        let why = text("channel_links_invite_gen_error");
        let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
        return back(&visit, &request, failure).await;
    };
    let said = text(if made.is_in_topics {
        "channel_links_invite_topic_toast"
    } else {
        "channel_links_invite_generated_toast"
    });
    if !is_from_htmx(&request.headers) {
        // It is shown once: the page opened again can't hold it.
        info!(request.notices => made.url);
        return Ok(opened_again(&visit, &request, Some(&said)).await);
    }
    request.context.insert("text", &texts(WINDOW_TEXTS));
    let made = render_page(request, INVITATION, None, "invite", &made);
    Ok(saying(made, &said))
}

/// `POST /channel-links/{link_id}/members`: one more channel.
pub async fn add_member(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = match sent::<NewMember>(&request, NewMember::NAME).await {
        Ok(form) => form,
        Err(failure) => return back(&visit, &request, failure).await,
    };
    let path = path_of(&request, "/members");
    if let Err(refusal) = visit.send_to_bot(Method::POST, &path, &form.body()).await {
        return back(&visit, &request, told(refusal)).await;
    }
    let said = text("channel_links_member_added_toast");
    set_again(&engine, &visit, request, false, &said).await
}

/// `POST /channel-links/{link_id}/members/{member_id}/{setting}`: `mode`, `relayMode`
/// or `enabled`, written as soon as it changes.
pub async fn change_member(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let setting = request.get_path("setting").unwrap_or_default();
    let change = if setting == "enabled" {
        let form = sent::<LinkSwitch>(&request, LinkSwitch::NAME).await;
        form.map(|form| Some(form.body()))
    } else {
        let form = sent::<MemberSettings>(&request, MemberSettings::NAME).await;
        form.map(|form| form.changed(setting))
    };
    let change = match change {
        Ok(Some(change)) => change,
        Ok(None) => return Ok(StatusCode::NOT_FOUND.into_response()),
        Err(failure) => return back(&visit, &request, failure).await,
    };
    let path = path_of_member(&request);
    if let Err(refusal) = visit.send_to_bot(Method::PATCH, &path, &change).await {
        return back(&visit, &request, told(refusal)).await;
    }
    let said = text("channel_links_member_updated_toast");
    set_again(&engine, &visit, request, true, &said).await
}

/// `POST /channel-links/{link_id}/members/{member_id}/remove`: the link goes with the
/// one before the last.
pub async fn remove_member(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = path_of_member(&request);
    if let Err(refusal) = visit.send_to_bot(Method::DELETE, &path, &json!({})).await {
        return back(&visit, &request, told(refusal)).await;
    }
    let said = text("channel_links_member_removed_toast");
    set_again(&engine, &visit, request, true, &said).await
}

/// The form `F` of `request`, or why it is refused.
async fn sent<F: RuniqueForm>(request: &Page, name: &'static str) -> Result<F, Failure> {
    let form = request.form::<F>(name);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// The link of the address, in the bot's API.
fn path_of(request: &Page, end: &str) -> String {
    let id = request.get_path("link_id").unwrap_or_default();
    format!("{PATH}/{}{end}", urlencoding::encode(id))
}

fn path_of_member(request: &Page) -> String {
    let id = request.get_path("member_id").unwrap_or_default();
    path_of(request, &format!("/members/{}", urlencoding::encode(id)))
}

fn told(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::why(refusal))
}

fn here(visit: &Visit) -> String {
    link_to(visit.guild_id(), PATH)
}

async fn back(visit: &Visit, request: &Page, failure: Failure) -> Result<Response, Failure> {
    Ok(refused(request, failure, &here(visit)).await)
}

/// The page, opened again without htmx.
async fn opened_again(visit: &Visit, request: &Page, said: Option<&str>) -> Response {
    if let Some(said) = said {
        success!(request.notices => said);
    }
    Redirect::to(&here(visit)).into_response()
}

/// The list as it is now, in its place.
async fn listed(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    said: Option<&str>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        return Ok(opened_again(visit, &request, said).await);
    }
    let Some((_, page, _)) = load(engine, visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = render_page(request, PART, None, NAME, &page);
    Ok(match said {
        Some(said) => saying(part, said),
        None => saved(part),
    })
}

/// The window of the link of the address as it is now, closed once there is no such
/// link, and the list behind it.
async fn set_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    keeps_addition: bool,
    said: &str,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        return Ok(opened_again(visit, &request, Some(said)).await);
    }
    let Some((_, page, links)) = load(engine, visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = request.get_path("link_id");
    let mut answer = Answer::default();
    match links.iter().find(|link| Some(link.id.as_str()) == id) {
        Some(link) => {
            let mut config = link.config(visit).await;
            config.keeps_addition = keeps_addition;
            answer.config = Some(config);
        }
        None => answer.closes_window = true,
    }
    Ok(saying(beside_list(request, page, answer), said))
}

/// `answer`, and the list as it is now.
async fn answered(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    answer: Answer,
    said: &str,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        // An invitation is shown once: the page opened again can't hold it.
        if let Some(url) = &answer.server_invite {
            info!(request.notices => url);
        }
        return Ok(opened_again(visit, &request, Some(said)).await);
    }
    let Some((_, page, _)) = load(engine, visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(saying(beside_list(request, page, answer), said))
}

fn beside_list(mut request: Page, mut page: LinkedChannelsPage, mut answer: Answer) -> Response {
    page.is_beside = true;
    answer.text = texts(WINDOW_TEXTS);
    request.context.insert(NAME, &page);
    render_page(request, ANSWER, None, "answer", &answer)
}
