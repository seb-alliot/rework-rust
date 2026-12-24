//! The links between the channels.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{answered, here, listed, path_of, sent_form, show_failure, told};
use crate::{Answer, PATH};
use base::common::web::response::Failure;
use formulaires::linked_channels::{LinkContent, LinkSwitch, NewChannelLink};
use pages_core::dashboard::{
    integrations::say_failed_action,
    shared::{
        forms::htmx_forms::check_action, page::member_visit::OwnVisit,
        writing::translated_texts::text,
    },
};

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
    let form = match sent_form::<LinkContent>(&request, LinkContent::NAME).await {
        Ok(form) => form,
        Err(failure) => return show_failure(&visit, &request, failure).await,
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
    let form = match sent_form::<LinkSwitch>(&request, LinkSwitch::NAME).await {
        Ok(form) => form,
        Err(failure) => return show_failure(&visit, &request, failure).await,
    };
    let path = path_of(&request, "");
    if let Err(refusal) = visit.send_to_bot(Method::PATCH, &path, &form.body()).await {
        return show_failure(&visit, &request, told(refusal)).await;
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
        return show_failure(&visit, &request, told(refusal)).await;
    }
    listed(&engine, &visit, request, None).await
}
