//! The servers of a link, and those invited to it.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{opened_again, path_of, redraw_link_window, sent_form, show_failure, told};
use crate::{Invite, WINDOW_TEXTS};
use base::common::web::response::Failure;
use formulaires::linked_channels::{LinkSwitch, MemberSettings, NewMember};
use pages_core::dashboard::shared::{
    forms::htmx_forms::{check_action, is_from_htmx, with_failure_message},
    page::member_visit::{OwnVisit, render_page},
    writing::translated_texts::{text, texts},
};

/// The invitation of a link, where its button was.
const INVITATION: &str = "pages/dashboard/integrations/_link_invitation.html";

/// `POST /channel-links/{link_id}/invite`: an invitation to this server, that the bot
/// writes in the description of the channels.
pub async fn invite(OwnVisit(visit): OwnVisit, mut request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = path_of(&request, "/invite");
    let made = visit.send_to_bot(Method::POST, &path, &json!({})).await;
    let made = match made {
        Err(refusal) if refusal.is_unanswered() => {
            return show_failure(&visit, &request, told(refusal)).await;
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
        return show_failure(&visit, &request, failure).await;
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
    Ok(with_failure_message(made, &said))
}

/// `POST /channel-links/{link_id}/members`: one more channel.
pub async fn add_member(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = match sent_form::<NewMember>(&request, NewMember::NAME).await {
        Ok(form) => form,
        Err(failure) => return show_failure(&visit, &request, failure).await,
    };
    let path = path_of(&request, "/members");
    if let Err(refusal) = visit.send_to_bot(Method::POST, &path, &form.body()).await {
        return show_failure(&visit, &request, told(refusal)).await;
    }
    let said = text("channel_links_member_added_toast");
    redraw_link_window(&engine, &visit, request, false, &said).await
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
        let form = sent_form::<LinkSwitch>(&request, LinkSwitch::NAME).await;
        form.map(|form| Some(form.body()))
    } else {
        let form = sent_form::<MemberSettings>(&request, MemberSettings::NAME).await;
        form.map(|form| form.changed(setting))
    };
    let change = match change {
        Ok(Some(change)) => change,
        Ok(None) => return Ok(StatusCode::NOT_FOUND.into_response()),
        Err(failure) => return show_failure(&visit, &request, failure).await,
    };
    let path = path_of_member(&request);
    if let Err(refusal) = visit.send_to_bot(Method::PATCH, &path, &change).await {
        return show_failure(&visit, &request, told(refusal)).await;
    }
    let said = text("channel_links_member_updated_toast");
    redraw_link_window(&engine, &visit, request, true, &said).await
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
        return show_failure(&visit, &request, told(refusal)).await;
    }
    let said = text("channel_links_member_removed_toast");
    redraw_link_window(&engine, &visit, request, true, &said).await
}

fn path_of_member(request: &Page) -> String {
    let id = request.get_path("member_id").unwrap_or_default();
    path_of(request, &format!("/members/{}", urlencoding::encode(id)))
}
