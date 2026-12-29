//! The links between the channels.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{answered, here, link_of, listed, sent_form, show_failure};
use crate::Answer;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::done_by,
    integrations::say_failed_action,
    visit::member_visit::{OwnVisit, Visit},
};
use forms_linked_channels::{LinkContent, LinkSwitch, NewChannelLink};
use guild_channels::bridges::channel_links::{changes, opening};
use guild_core::access::Own;
use tools::{forms::htmx_forms::check_action, writing::translated_texts::text};

/// `POST /channel-links`: links the channels, and creates those that were asked for.
pub async fn link_channels(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = match sent_form::<NewChannelLink>(&request, NewChannelLink::NAME).await {
        Ok(form) => form,
        Err(failure) => return show_failure(&visit, &request, failure).await,
    };
    let member = visit.member.clone();
    let opened = opening::open(visit.engine(), Own(member), JsonBody(form.body()));
    let tied = match done_by(opened).await {
        Ok(tied) => tied,
        Err(failure) => return say_failed_action(request, failure, &here(&visit)).await,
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

/// Writes `body` in the link of the address.
async fn change(visit: &Visit, request: &Page, body: Value) -> Result<(), Failure> {
    let member = Own(visit.member.clone());
    let link = link_of(visit, request);
    done_by(changes::save(visit.engine(), member, link, JsonBody(body))).await?;
    Ok(())
}

/// `POST /channel-links/{link_id}`: its name and what goes through it.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = match sent_form::<LinkContent>(&request, LinkContent::NAME).await {
        Ok(form) => form,
        Err(failure) => return show_failure(&visit, &request, failure).await,
    };
    if let Err(failure) = change(&visit, &request, form.body()).await {
        return say_failed_action(request, failure, &here(&visit)).await;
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
    let form = match sent_form::<LinkSwitch>(&request, LinkSwitch::NAME).await {
        Ok(form) => form,
        Err(failure) => return show_failure(&visit, &request, failure).await,
    };
    if let Err(failure) = change(&visit, &request, form.body()).await {
        return show_failure(&visit, &request, failure).await;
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
    let member = Own(visit.member.clone());
    let removed = changes::remove(visit.engine(), member, link_of(&visit, &request));
    if let Err(failure) = done_by(removed).await {
        return show_failure(&visit, &request, failure).await;
    }
    listed(&engine, &visit, request, None).await
}
