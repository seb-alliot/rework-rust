//! What the page changes.
//!
//! What is saved as it is picked is drawn again even when it is refused, as it was;
//! the forms with a button keep what the member wrote.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    success,
};

use super::{PATH, Part, drawn, saved::settings_of, server_channels::ServerChannels};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    economy::page_writes::sent_form_values,
    staff::answers::sent_form_and_values,
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::features::sections;
use guild_discord_logs::{
    EVENT_TYPES, changes,
    formulaires::{
        ChangeRecording, EventRouting, FamilyChannels, IgnoredChannels, LogDisplay, LogPlaces,
    },
};
use guild_settings as settings;
use tools::{
    answers::route_answers::read_long_answer_or_say,
    forms::htmx_forms::{
        accepted, check_token, is_from_htmx, refused, saved_form, saying_failed, sent_field,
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
    let (form, _) = sent_form_and_values::<LogDisplay>(&request).await?;
    let saved = settings_of(&engine, &visit).await;
    let body = form.change(saved.as_ref());
    save_publication(&engine, &visit, request, &body, Part::Display).await
}

/// `POST /logs/settings/families`: the channel of each family.
pub async fn save_families(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = accepted::<FamilyChannels>(&request, FamilyChannels::NAME).await?;
    let body = form.change();
    save_publication(&engine, &visit, request, &body, Part::Channels).await
}

async fn save_publication(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    body: &Value,
    part: Part,
) -> Result<Response, Failure> {
    match changes::publication::save(engine, &visit.member, body).await {
        Ok(_) => answered(engine, visit, request, part, "lg_display_saved").await,
        Err(why) => {
            put_back(
                engine,
                visit,
                request,
                part,
                &why.said().unwrap_or_else(|| text("api_err_server")),
            )
            .await
        }
    }
}

/// `POST /logs/settings/channel`: the usual channel, a setting of the server.
pub async fn save_usual_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = accepted::<LogPlaces>(&request, LogPlaces::NAME).await?;
    let part = Part::Channels;
    if !visit.member.access.can_manage_settings() {
        let why = text("common_reason_no_permission");
        return put_back(&engine, &visit, request, part, &why).await;
    }
    match save_server(&visit, form.change()).await {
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
    let (form, _) = sent_form_and_values::<IgnoredChannels>(&request).await?;
    if !visit.member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    match save_server(&visit, form.change()).await {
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
    let form = accepted::<EventRouting>(&request, EventRouting::NAME).await?;
    match changes::events::save(&engine, &visit.member, &form.change()).await {
        Ok(_) => answered(&engine, &visit, request, Part::Types, "lg_events_saved").await,
        Err(why) => {
            let back = link_to(visit.guild_id(), PATH);
            Ok(refused(&request, why, &back).await)
        }
    }
}

/// `POST /logs/settings/types/test`: a message where the logs of this kind go. The
/// page stays as it is.
pub async fn try_type(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let asked = sent_field(&request, "type");
    let Some(kind) = EVENT_TYPES.iter().find(|kind| **kind == asked) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let back = link_to(visit.guild_id(), PATH);
    let channel_id = match changes::trial::try_out(&engine, &visit.member, kind).await {
        Ok(channel_id) => channel_id,
        Err(why) => return Ok(refused(&request, why, &back).await),
    };
    let server = ServerChannels::ask(&visit).await;
    let channel = server.label(&channel_id);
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
    let sent = sent_form_values::<ChangeRecording>(&request).await?;
    if !visit.member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    match changes::kept_changes::save(&engine.db, &visit.member, &sent).await {
        Ok(_) => answered(&engine, &visit, request, Part::Capture, "audit_saved").await,
        Err(why) => {
            let back = link_to(visit.guild_id(), PATH);
            Ok(refused(&request, why, &back).await)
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
    let failure = Failure::wrong_saying(why);
    refused(request, failure, &link_to(visit.guild_id(), PATH)).await
}
