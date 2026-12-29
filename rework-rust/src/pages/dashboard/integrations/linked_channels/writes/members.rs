//! The servers of a link, and those invited to it.
use runique::{http::request::Request as Page, prelude::*};

use super::{link_of, opened_again, redraw_link_window, sent_form, show_failure};
use crate::{Invite, WINDOW_TEXTS};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::done_by,
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use forms_linked_channels::{LinkSwitch, MemberSettings, NewMember};
use guild_channels::bridges::channel_links::{linked_channels, server_invitations};
use guild_core::access::Own;
use tools::{
    forms::htmx_forms::{check_action, is_from_htmx, with_failure_message},
    writing::{kept_texts::kept_texts, translated_texts::text},
};

/// The invitation of a link, where its button was.
const INVITATION: &str = "pages/dashboard/integrations/_link_invitation.html";

/// `POST /channel-links/{link_id}/invite`: an invitation to this server, that the bot
/// writes in the description of the channels.
pub async fn invite(OwnVisit(visit): OwnVisit, mut request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let member = Own(visit.member.clone());
    let link = link_of(&visit, &request);
    let made = done_by(server_invitations::invite(visit.engine(), member, link)).await;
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
    request.context.insert("text", kept_texts(WINDOW_TEXTS));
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
    let member = Own(visit.member.clone());
    let link = link_of(&visit, &request);
    let added = linked_channels::add(visit.engine(), member, link, JsonBody(form.body()));
    if let Err(failure) = done_by(added).await {
        return show_failure(&visit, &request, failure).await;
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
    let member = Own(visit.member.clone());
    let linked = linked_of(&visit, &request);
    let changed = linked_channels::change(visit.engine(), member, linked, JsonBody(change));
    if let Err(failure) = done_by(changed).await {
        return show_failure(&visit, &request, failure).await;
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
    let member = Own(visit.member.clone());
    let linked = linked_of(&visit, &request);
    let removed = linked_channels::remove(visit.engine(), member, linked);
    if let Err(failure) = done_by(removed).await {
        return show_failure(&visit, &request, failure).await;
    }
    let said = text("channel_links_member_removed_toast");
    redraw_link_window(&engine, &visit, request, true, &said).await
}

/// The channel of the address, in its link.
fn linked_of(visit: &Visit, request: &Page) -> Path<(String, String, String)> {
    let Path((guild_id, link_id)) = link_of(visit, request);
    let id = request.get_path("member_id").unwrap_or_default();
    Path((guild_id, link_id, id.to_string()))
}
