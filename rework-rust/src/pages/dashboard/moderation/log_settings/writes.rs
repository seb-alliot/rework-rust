//! What the page changes. The bot saves what it holds in its memory, checks the
//! channels on Discord and writes there.
//!
//! What is saved as it is picked is drawn again even when it is refused, as it was;
//! the forms with a button keep what the member wrote.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use super::{PATH, Part, capture, drawn, saved::settings_of, server_channels::ServerChannels};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    moderation::answers::from_bot,
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::features::sections;
use guild_discord_logs::{
    EVENT_TYPES, formulaires::FAMILIES, publication_settings::PublicationSettings,
};
use guild_settings as settings;
use tools::{
    answers::{refusal_texts::refusal_text, route_answers::read_long_answer_or_say},
    forms::htmx_forms::{
        check_token, is_from_htmx, refused, saved_form, saying_failed, sent_field,
        with_failure_message,
    },
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// `POST /logs/settings/display`: the format, the files and the memory.
pub async fn save_display(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let saved = settings_of(&engine, &visit).await;
    let body = changed_display(&request, saved.as_ref());
    save_publication(&engine, &visit, request, &body, Part::Display).await
}

/// `POST /logs/settings/families`: the channel of each family.
pub async fn save_families(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let mut channels = json!({});
    for family in FAMILIES {
        let channel = sent_field(&request, &format!("channel_{family}"));
        if !channel.is_empty() {
            channels[family] = json!(channel);
        }
    }
    let body = json!({ "categoryChannels": channels });
    save_publication(&engine, &visit, request, &body, Part::Channels).await
}

/// Only what differs from what is `saved`: the bot names it in the journal.
fn changed_display(request: &Page, saved: Option<&PublicationSettings>) -> Value {
    let mut body = json!({});
    let format = sent_field(request, "format");
    if !format.is_empty() && saved.is_none_or(|saved| saved.format != format) {
        body["format"] = json!(format);
    }
    let copies = !sent_field(request, "attachmentCopy").is_empty();
    if saved.is_none_or(|saved| saved.attachment_copy != copies) {
        body["attachmentCopy"] = json!(copies);
    }
    let hours = sent_field(request, "messageCacheHours").parse::<i32>().ok();
    if let Some(hours) = hours
        && saved.is_none_or(|saved| saved.message_cache_hours != hours)
    {
        body["messageCacheHours"] = json!(hours);
    }
    body
}

async fn save_publication(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    body: &Value,
    part: Part,
) -> Result<Response, Failure> {
    match visit.send_to_bot(Method::PUT, "/logs/settings", body).await {
        Ok(_) => answered(engine, visit, request, part, "lg_display_saved").await,
        Err(refusal) => put_back(engine, visit, request, part, &refusal_text(refusal)).await,
    }
}

/// `POST /logs/settings/channel`: the usual channel, a setting of the server.
pub async fn save_usual_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let part = Part::Channels;
    if !visit.member.access.can_manage_settings() {
        let why = text("common_reason_no_permission");
        return put_back(&engine, &visit, request, part, &why).await;
    }
    let body = json!({ "logChannelId": sent_field(&request, "channel") });
    match save_server(&visit, body).await {
        Ok(()) => answered(&engine, &visit, request, part, "lg_log_channel_updated").await,
        Err(why) => put_back(&engine, &visit, request, part, &why).await,
    }
}

/// `POST /logs/settings/ignored`: the channels the logs leave out.
pub async fn save_ignored_channels(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    if !visit.member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    let channels = sent_field(&request, "channels").split(',');
    let channels: Vec<&str> = channels.filter(|id| !id.is_empty()).collect();
    let body = json!({ "logIgnoredChannelIds": channels });
    match save_server(&visit, body).await {
        Ok(()) => answered(&engine, &visit, request, Part::Channels, "lg_events_saved").await,
        Err(why) => Ok(kept_as_sent(&visit, &request, &why).await),
    }
}

async fn save_server(visit: &Visit, body: Value) -> Result<(), String> {
    let write = settings::save_settings(visit.engine(), visit.member.clone(), JsonBody(body));
    read_long_answer_or_say::<Value>(write).await.map(|_| ())
}

/// `POST /logs/settings/types`: every kind of log at once.
pub async fn save_types(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let sent: HashSet<&str> = sent_field(&request, "types").split(',').collect();
    let configs: Vec<Value> = EVENT_TYPES
        .iter()
        .filter(|kind| sent.contains(*kind))
        .map(|kind| {
            let channel = sent_field(&request, &format!("channel_{kind}"));
            json!({
                "eventType": kind,
                "enabled": !sent_field(&request, &format!("on_{kind}")).is_empty(),
                "channelId": Some(channel).filter(|id| !id.is_empty()),
            })
        })
        .collect();
    let (path, body) = ("/logs/event-configs", json!({ "configs": configs }));
    match visit.send_to_bot(Method::PUT, path, &body).await {
        Ok(_) => answered(&engine, &visit, request, Part::Types, "lg_events_saved").await,
        Err(refusal) => {
            let back = link_to(visit.guild_id(), PATH);
            Ok(refused(&request, from_bot(refusal), &back).await)
        }
    }
}

/// `POST /logs/settings/types/test`: a message where the logs of this kind go. The
/// page stays as it is.
pub async fn try_type(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_token(&request)?;
    let asked = sent_field(&request, "type");
    let Some(kind) = EVENT_TYPES.iter().find(|kind| **kind == asked) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let back = link_to(visit.guild_id(), PATH);
    let path = format!("/logs/event-configs/{kind}/test");
    let sent = match visit.send_to_bot(Method::POST, &path, &json!({})).await {
        Ok(sent) => sent,
        Err(refusal) => return Ok(refused(&request, from_bot(refusal), &back).await),
    };
    let server = ServerChannels::ask(&visit).await;
    let channel = server.label(sent["channelId"].as_str().unwrap_or_default());
    let said = text_with("lg_test_sent", &[("channel", &channel)]);
    if is_from_htmx(&request.headers) {
        let nothing = StatusCode::NO_CONTENT.into_response();
        return Ok(with_failure_message(nothing, &said));
    }
    success!(request.notices => said);
    Ok(Redirect::to(&back).into_response())
}

/// `POST /logs/settings/capture`: which changes of the server are kept.
pub async fn save_capture(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    if !visit.member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    let (path, body) = ("/audit-events/config", capture::body(&request));
    match visit.send_to_bot(Method::PATCH, path, &body).await {
        Ok(_) => answered(&engine, &visit, request, Part::Capture, "audit_saved").await,
        Err(refusal) => {
            let back = link_to(visit.guild_id(), PATH);
            Ok(refused(&request, from_bot(refusal), &back).await)
        }
    }
}

/// The part once saved; its form says so by its `data-saved`.
async fn answered(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    part: Part,
    said: &str,
) -> Result<Response, Failure> {
    if is_from_htmx(&request.headers) {
        return Ok(saved_form(drawn(engine, visit, request, part).await?));
    }
    success!(request.notices => text(said));
    Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response())
}

/// The part as it still is, with why nothing changed.
async fn put_back(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    part: Part,
    why: &str,
) -> Result<Response, Failure> {
    if is_from_htmx(&request.headers) {
        let part = drawn(engine, visit, request, part).await?;
        return Ok(saying_failed(part, why));
    }
    Ok(kept_as_sent(visit, &request, why).await)
}

/// The page keeps what the member picked, and says why it is refused.
async fn kept_as_sent(visit: &Visit, request: &Page, why: &str) -> Response {
    let failure = Failure::refused(StatusCode::BAD_REQUEST, why);
    refused(request, failure, &link_to(visit.guild_id(), PATH)).await
}
