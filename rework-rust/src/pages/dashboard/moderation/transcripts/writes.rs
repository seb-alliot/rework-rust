//! What is done of a whole transcript: the bot does it, and checks who asks,
//! but for the deletion.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    PATH,
    bot_answers::{Meta, SharedLink},
    desk::{Desk, address_of, asked_transcript},
    show_part,
    viewer::{EditPanel, ShownLink, ShownShare, ShownTranscript, path_of},
};
use base_bot::relay::Refusal;
use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::written_by,
    staff::answers::sent_form_and_values,
    visit::member_visit::{OwnVisit, Visit},
};
use form_shared::settings_parts::{CheckedFields, field_text};
use guild_core::features::sections::admins_only;
use guild_tickets::{
    formulaires::{TranscriptCopy, TranscriptDetails, TranscriptPlace, TranscriptShare},
    records::transcripts,
};
use tools::{
    answers::{
        refusal_texts::{refused_by_bot, refused_saying},
        route_answers::path_with,
    },
    forms::htmx_forms::{check_token, refused, saved_form, with_failure_message},
    page::page_links::link_to,
    writing::translated_texts::text,
};

pub fn failed(refusal: Refusal) -> Failure {
    refused_by_bot(refusal)
}

/// The same for what only a copy takes.
pub fn failed_on_original(refusal: Refusal) -> Failure {
    if refusal.status == StatusCode::CONFLICT {
        return Failure::refused(StatusCode::CONFLICT, &text("tl_err_original"));
    }
    failed(refusal)
}

/// What a button answers when the bot refuses: the window stays as it is.
pub async fn say_why(request: &Page, visit: &Visit, failure: Failure) -> Response {
    refused(request, failure, &link_to(visit.guild_id(), PATH)).await
}

/// The transcript the bot just made.
pub fn created_id(answer: &Value) -> Result<String, Refusal> {
    let id = answer["id"].as_str().map(str::to_string);
    id.ok_or_else(|| StatusCode::BAD_GATEWAY.into())
}

fn asked(request: &Page) -> Result<String, Failure> {
    check_token(request)?;
    asked_transcript(request)
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &text("api_err_not_found")))
}

/// `POST /logs/transcripts/{transcript_id}`: the title and the note of a copy.
pub async fn edit(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let id = asked(&request)?;
    let (_, body) = sent_form_and_values::<TranscriptDetails>(&request).await?;
    let body = Value::Object(body);
    let edited = visit.send_to_bot(Method::PATCH, &path_of(&id), &body).await;
    let meta: Meta = match edited {
        Ok(answer) => serde_json::from_value(answer)?,
        Err(refusal) => {
            let why = failed_on_original(refusal);
            return Ok(say_why(&request, &visit, why).await);
        }
    };
    let panel = EditPanel {
        address: address_of(visit.guild_id(), &id),
        title: meta.title.unwrap_or_default(),
        notes: meta.notes.unwrap_or_default(),
    };
    Ok(saved_form(show_part(request, "edit", panel)))
}

/// `POST /logs/transcripts/{transcript_id}/copy`: answers with the copy.
pub async fn copy(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = asked(&request)?;
    let (form, _) = sent_form_and_values::<TranscriptCopy>(&request).await?;
    let desk = Desk::open(&engine, &visit).await?;
    let body = asked_copy(&form, &desk);
    let path = format!("{}/copy", path_of(&id));
    let made = visit.send_to_bot(Method::POST, &path, &body).await;
    match made.and_then(|answer| created_id(&answer)) {
        Ok(id) => {
            let transcript = ShownTranscript::ask(&desk, &id).await;
            Ok(saved_form(show_part(request, "viewer", transcript)))
        }
        Err(refusal) => Ok(say_why(&request, &visit, failed_on_original(refusal)).await),
    }
}

/// Over a period or around an entry; the whole of it for the button of an original, whose
/// form has no field. The bot itself takes over what was edited in a copy.
fn asked_copy(form: &TranscriptCopy, desk: &Desk<'_>) -> Value {
    let sent = |name: &str| field_text(form.forms(), name);
    let mut body = match sent("mode") {
        "window" => {
            let instant = |name: &str| desk.instant(sent(name), sent("zone")).unwrap_or_default();
            json!({ "from": instant("from"), "to": instant("to") })
        }
        "anchor" => {
            let count = |name: &str| sent(name).parse::<u32>().unwrap_or_default();
            json!({
                "anchorEntryId": sent("anchor"),
                "contextBefore": count("before"),
                "contextAfter": count("after"),
            })
        }
        _ => return json!({}),
    };
    body["includeDeleted"] = form.is_on("include_deleted").into();
    if !sent("title").is_empty() {
        body["title"] = sent("title").into();
    }
    body
}

/// `POST /logs/transcripts/{transcript_id}/resync`
pub async fn resync(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = asked(&request)?;
    let desk = Desk::open(&engine, &visit).await?;
    let path = format!("{}/resync", path_of(&id));
    if let Err(refusal) = visit.send_to_bot(Method::POST, &path, &json!({})).await {
        return Ok(say_why(&request, &visit, failed_on_original(refusal)).await);
    }
    let transcript = ShownTranscript::ask(&desk, &id).await;
    let shown = show_part(request, "viewer", transcript);
    Ok(with_failure_message(shown, &text("tl_ok_resynced")))
}

/// `POST /logs/transcripts/{transcript_id}/delete`: closes the window. One rule
/// deletes them all, that of the tickets: for administrators.
pub async fn delete_transcript(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = asked(&request)?;
    let removed = if visit.member.access.can_manage_settings() {
        written_by(async {
            let transcript = path_with("transcript_id", &id)?;
            transcripts::remove(visit.engine(), visit.member.clone(), transcript).await
        })
        .await
    } else {
        Err(admins_only())
    };
    match removed {
        Ok(_) => Ok(saved_form(StatusCode::OK.into_response())),
        Err(failure) => Ok(say_why(&request, &visit, failure).await),
    }
}

/// `POST /logs/transcripts/{transcript_id}/share`: makes its public link.
pub async fn share(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = asked(&request)?;
    let (form, _) = sent_form_and_values::<TranscriptShare>(&request).await?;
    let desk = Desk::open(&engine, &visit).await?;
    let path = format!("{}/share", path_of(&id));
    let change = form.change();
    let made = visit.send_to_bot(Method::POST, &path, &change).await;
    let link: SharedLink = match made {
        Ok(answer) => serde_json::from_value(answer)?,
        Err(refusal) => {
            tracing::warn!(status = %refusal.status, "lien de partage refusé par le bot");
            let why = refused_saying(refusal, |_| text("tl_err_share"));
            return Ok(say_why(&request, &visit, why).await);
        }
    };
    let link = ShownLink::of(&desk, &link);
    Ok(saved_form(share_link(request, &visit, &id, Some(link))))
}

/// `POST /logs/transcripts/{transcript_id}/unshare`: revokes it.
pub async fn unshare(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let id = asked(&request)?;
    let path = format!("{}/share", path_of(&id));
    if let Err(refusal) = visit.send_to_bot(Method::DELETE, &path, &json!({})).await {
        return Ok(say_why(&request, &visit, failed(refusal)).await);
    }
    let part = share_link(request, &visit, &id, None);
    Ok(with_failure_message(part, &text("tl_ok_unshared")))
}

fn share_link(request: Page, visit: &Visit, id: &str, link: Option<ShownLink>) -> Response {
    let share = ShownShare {
        address: address_of(visit.guild_id(), id),
        link,
        channels: Vec::new(),
    };
    show_part(request, "link", share)
}

/// `POST /logs/transcripts/{transcript_id}/post`: tells of it in a channel.
pub async fn post_in_channel(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = asked(&request)?;
    let (form, _) = sent_form_and_values::<TranscriptPlace>(&request).await?;
    let path = format!("{}/post", path_of(&id));
    match visit.send_to_bot(Method::POST, &path, &form.change()).await {
        Ok(_) => Ok(saved_form(StatusCode::NO_CONTENT.into_response())),
        Err(refusal) => Ok(say_why(&request, &visit, failed(refusal)).await),
    }
}
