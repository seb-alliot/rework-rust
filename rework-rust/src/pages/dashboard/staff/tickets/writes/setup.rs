//! The settings, the panel, the members kept out and the transcripts.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, json},
        *,
    },
    success,
};

use super::{Done, answer};
use crate::PATH;
use base_web::response::Failure;
use dashboard_frame::{
    staff::answers::{answer_of_write, by_bot, named, sent_fields},
    visit::{
        member_visit::{OwnVisit, Visit},
        opened_page::OpenedPage,
    },
};
use guild_tickets::{
    self as tickets,
    formulaires::{BlacklistedMember, TicketSettings},
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{
        check_action, check_token, is_from_htmx, leaving_for, refused, saying_failed,
        with_failure_message,
    },
    writing::translated_texts::{text, text_with},
};

/// `POST /tickets/blacklist/new`.
pub async fn add_ban(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<BlacklistedMember>(BlacklistedMember::NAME);
        let member = &visit.member;
        answer_of_write(tickets::setup::blacklist::add_sent(
            &engine, member, form, &request,
        ))
        .await?;
        Ok(Done::saying("e1_tickets_bl_added"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/blacklist/{user_id}/lift`.
pub async fn lift_ban(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "user_id");
    let lifted = answer_of_write(async {
        let account = path_with("user_id", &id)?;
        tickets::setup::blacklist::remove(visit.engine(), visit.member.clone(), account).await
    })
    .await;
    let done = lifted.map(|_| Done::saying("e1_tickets_bl_removed"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/transcripts/{transcript_id}/delete`, from the list or from its reader.
pub async fn remove_transcript(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "transcript_id");
    let removed = answer_of_write(async {
        let transcript = path_with("transcript_id", &id)?;
        tickets::records::transcripts::remove(visit.engine(), visit.member.clone(), transcript)
            .await
    })
    .await;
    let done = removed.map(|_| Done::quietly().closing("transcript"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/config/save`.
pub async fn save_config(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<TicketSettings>(TicketSettings::NAME);
        let member = &visit.member;
        answer_of_write(tickets::setup::change_settings::change_sent(
            &engine, member, form, &request,
        ))
        .await?;
        Ok(Done::saying("e1_tickets_config_saved"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/config/panel`: the bot sends the panel, or that of the kind `typeId`,
/// from the settings it has: those of the page are saved first, unless it says they are
/// `unchanged`. The page stays as it is.
pub async fn send_panel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let address = OpenedPage::of(&visit, &request, PATH).address();
    let fields = sent_fields(&request);
    if !fields.contains_key("unchanged") {
        let form = request.form::<TicketSettings>(TicketSettings::NAME);
        let member = &visit.member;
        let saved = answer_of_write(tickets::setup::change_settings::change_sent(
            &engine, member, form, &request,
        ));
        if let Err(failure) = saved.await {
            return Ok(refused(&request, failure, &address).await);
        }
    }
    let mut body = Map::new();
    if let Some(kind) = fields.get("typeId").filter(|kind| !kind.is_empty()) {
        body.insert("typeId".into(), json!(kind));
    }
    let sent = by_bot(&visit, Method::POST, "/tickets/config/send-embed", body).await;
    if !is_from_htmx(&request.headers) {
        if let Err(failure) = sent {
            return Ok(refused(&request, failure, &address).await);
        }
        success!(request.notices => text("e1_tickets_panel_sent"));
        return Ok(leaving_for(&request, &address));
    }
    let nothing_new = StatusCode::NO_CONTENT.into_response();
    Ok(match sent {
        Ok(_) => with_failure_message(nothing_new, &text("e1_tickets_panel_sent")),
        // The settings are saved all the same: the page must know.
        Err(Failure::Refused(_, said)) => {
            let why = said.get("error").and_then(|why| why.as_str());
            let why = why.map_or_else(|| text("e1_tickets_err_send_panel"), str::to_string);
            saying_failed(nothing_new, &why)
        }
        Err(failure) => failure.into_response(),
    })
}

/// `POST /tickets/config/setup`: the bot makes the channels and the role still missing.
pub async fn set_up(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let made = by_bot(&visit, Method::POST, "/tickets/config/setup", Map::new()).await;
    let done = made.map(|answer| {
        let items = answer["items"].as_array().map(Vec::as_slice);
        let created = items.unwrap_or_default().iter().filter(|item| {
            let is_created = item["created"].as_bool();
            is_created.unwrap_or_default()
        });
        let names: Vec<String> = created
            .map(|item| format!("#{}", item["name"].as_str().unwrap_or_default()))
            .collect();
        if names.is_empty() {
            return Done::saying("e1_tickets_setup_nothing");
        }
        let said = text_with("e1_tickets_setup_created", &[("names", &names.join(", "))]);
        Done {
            said: Some(said),
            ..Done::default()
        }
    });
    answer(&engine, &visit, request, done).await
}
