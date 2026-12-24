//! What the page changes. The bot saves what it holds in its memory, checks the
//! channels on Discord and writes there.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use super::{Sent, Tab, event_routing, show, show_at, structural_changes};
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::features::sections;
use guild_discord_logs::{EVENT_TYPES, formulaires::EventRouting};
use guild_settings as settings;
use pages_core::dashboard::{
    moderation::answers::from_bot,
    shared::{
        answers::{refusal_texts, route_answers::read_long_answer_or_say},
        forms::{
            form_choices::{channel_name, writable_channels},
            htmx_forms::{
                check_action, is_from_htmx, refused, saved_form, why_refused, with_failure_message,
            },
        },
        page::{
            member_visit::{OwnVisit, Visit},
            page_links::link_to,
        },
        writing::translated_texts::{text, text_with},
    },
};

/// `POST /logs/{tab}`: the settings of a tab.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    match request.get_path("tab") {
        Some("audit") => save_recording(&engine, &visit, request).await,
        Some("config") => save_places(&engine, &visit, request).await,
        _ => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

/// Which changes are kept.
async fn save_recording(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = structural_changes::sent_settings(&request, visit).await?;
    let mut form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(engine, visit, request, Some(Sent::Recording(form))).await,
    };
    let path = "/audit-events/config";
    match visit.send_to_bot(Method::PATCH, path, &form.body()).await {
        Ok(_) => show_page_again(engine, visit, request, Tab::Changes, "audit_saved").await,
        Err(refusal) => {
            form.forms_mut()
                .errors
                .push(refusal_texts::refusal_text(refusal));
            show(engine, visit, request, Some(Sent::Recording(form))).await
        }
    }
}

/// The usual channel, and those left out: settings of the server.
async fn save_places(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    if !visit.member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    let form = event_routing::sent_places(&request, visit).await?;
    let mut form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(engine, visit, request, Some(Sent::Places(form))).await,
    };
    let body = JsonBody(form.body());
    let write = settings::save_settings(visit.engine(), visit.member.clone(), body);
    match read_long_answer_or_say::<Value>(write).await {
        Ok(_) => show_page_again(engine, visit, request, Tab::Publication, "audit_saved").await,
        Err(why) => {
            form.forms_mut().errors.push(why);
            show(engine, visit, request, Some(Sent::Places(form))).await
        }
    }
}

/// `POST /logs/config/events`: every kind of event at once.
pub async fn save_routing(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    // Refused, the page keeps what the member picked.
    let back = link_to(visit.guild_id(), Tab::Publication.path());
    let form = request.form::<EventRouting>(EventRouting::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &back).await),
    };
    let path = "/logs/event-configs";
    match visit.send_to_bot(Method::PUT, path, &form.body()).await {
        Ok(_) => {
            show_page_again(
                &engine,
                &visit,
                request,
                Tab::Publication,
                "lg_events_saved",
            )
            .await
        }
        Err(refusal) => Ok(refused(&request, from_bot(refusal), &back).await),
    }
}

/// `POST /logs/config/events/{event_type}/test`: a message where the events of
/// this kind go. The page stays as it is.
pub async fn try_event(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = request.get_path("event_type").unwrap_or_default();
    let Some(kind) = EVENT_TYPES.iter().find(|kind| **kind == asked) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let back = link_to(visit.guild_id(), Tab::Publication.path());
    let path = format!("/logs/event-configs/{kind}/test");
    let sent = match visit.send_to_bot(Method::POST, &path, &json!({})).await {
        Ok(sent) => sent,
        Err(refusal) => return Ok(refused(&request, from_bot(refusal), &back).await),
    };
    let channels = writable_channels(&visit).await.unwrap_or_default();
    let channel = channel_name(sent["channelId"].as_str().unwrap_or_default(), &channels);
    let said = text_with("lg_test_sent", &[("channel", &channel)]);
    if is_from_htmx(&request.headers) {
        return Ok(with_failure_message(
            StatusCode::NO_CONTENT.into_response(),
            &said,
        ));
    }
    success!(request.notices => said);
    Ok(Redirect::to(&back).into_response())
}

/// The tab once saved, as it was filtered.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    said: &str,
) -> Result<Response, Failure> {
    if is_from_htmx(&request.headers) {
        let part = show_at(engine, visit, request, tab.path(), None).await?;
        return Ok(saved_form(part));
    }
    success!(request.notices => text(said));
    Ok(Redirect::to(&link_to(visit.guild_id(), tab.path())).into_response())
}
