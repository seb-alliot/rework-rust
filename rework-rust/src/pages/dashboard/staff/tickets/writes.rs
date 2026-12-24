//! What is written from the page of the tickets. The bot does what Discord has to hear
//! of; the rest is written here. Each route checks by itself who may write.
use runique::{
    axum::{body::Bytes, http::Uri},
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    success,
};

use super::{CONTENT, MODULE, NAME, PATH, Tab, macros, page_of};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::tickets::{
        ChannelName, NewBan, OwnSignature, SavedMacro, StaffAnswer, TicketAssignee, TicketClosing,
        TicketConfig, TicketLock, TicketPriority, TicketRejection, TicketTags,
    },
    guild::{access::Own, tickets},
    pages::dashboard::{
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, leaving_for, moved_to, refused, saying, why_refused,
            },
            list_pins,
            member_visit::{OwnVisit, Visit, render_page},
            opened_page::OpenedPage,
            page_links::{link_to, query_of},
            route_answers::path_with,
            translated_texts::{text, text_with},
        },
        staff::answers::{by_bot, encoded, from_bot, named, sent_fields, sent_with, written},
    },
};

/// The macro that isn't saved yet, in the address.
const NEW: &str = "new";

/// What a write leaves on the page.
#[derive(Default)]
struct Done {
    said: Option<String>,
    /// What the address opened, and no longer does.
    closes: &'static str,
}

impl Done {
    fn quietly() -> Self {
        Self::default()
    }

    fn saying(key: &str) -> Self {
        Self {
            said: Some(text(key)),
            ..Self::default()
        }
    }

    fn closing(self, closes: &'static str) -> Self {
        Self { closes, ..self }
    }
}

/// The page as it is after what was done, or why it wasn't.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Done, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let done = match done {
        Ok(done) => done,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    let asked: Vec<(String, String)> = opened.asked();
    let kept: Vec<(&str, &str)> = asked
        .iter()
        .filter(|(name, _)| done.closes.is_empty() || name != done.closes)
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let query = query_of(&kept);
    let opened = opened.asking(query.trim_start_matches('?'));
    let address = opened.address();
    if !is_from_htmx(&request.headers) {
        if let Some(said) = done.said {
            success!(request.notices => said);
        }
        return Ok(leaving_for(&request, &address));
    }
    let tab = Tab::named(&opened.tab).unwrap_or(Tab::Inbox);
    let asked = address.parse::<Uri>().unwrap_or_default();
    let Some((_, page)) = page_of(engine, visit, tab, &asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = moved_to(render_page(request, CONTENT, None, NAME, &page), &address);
    Ok(match done.said {
        Some(said) => saying(part, &said),
        None => part,
    })
}

// The inbox.

/// Where the bot takes what is done with the ticket of the address.
fn to_bot(request: &Page, deed: &str) -> String {
    format!("/tickets/{}/{deed}", encoded(request, "ticket_id"))
}

/// `POST /tickets/inbox/{ticket_id}/{deed}`: what needs no field.
pub async fn act(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let deed = named(&request, "deed");
    let done = match deed.as_str() {
        "claim" | "reopen" | "archive" => Done::quietly(),
        "delete" => Done::quietly().closing("ticket"),
        "restore" => Done::saying("e1_tickets_restored_toast"),
        "approve" => Done::saying("tr_approved"),
        "wellbeing" => return transfer(&engine, &visit, request).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let acted = by_bot(&visit, Method::POST, &to_bot(&request, &deed), Map::new()).await;
    answer(&engine, &visit, request, acted.map(|_| done)).await
}

/// Into the confidential follow-up of the wellbeing team, whose case opens.
async fn transfer(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let closes = sent_fields(&request).get("closes").map(String::as_str) == Some("true");
    let body = json!({ "ticketId": named(&request, "ticket_id"), "closeTicket": closes });
    let path = "/wellbeing/cases/from-ticket";
    let sent = visit.send_to_bot(Method::POST, path, &body).await;
    let case = match sent.map_err(from_bot) {
        Ok(case) => case,
        Err(failure) => return answer(engine, visit, request, Err(failure)).await,
    };
    let case = query_of(&[("case", case["caseId"].as_str().unwrap_or_default())]);
    let address = format!("{}{case}", link_to(visit.guild_id(), "/wellbeing"));
    Ok(leaving_for(&request, &address))
}

/// `POST /tickets/inbox/{ticket_id}/message`.
pub async fn answer_member(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_with::<StaffAnswer>(&request).await?;
        by_bot(&visit, Method::POST, &to_bot(&request, "message"), body).await?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/assign`.
pub async fn assign(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_with::<TicketAssignee>(&request).await?;
        by_bot(&visit, Method::POST, &to_bot(&request, "assign"), body).await?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/close`.
pub async fn close(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<TicketClosing>(TicketClosing::NAME);
        let form = match ValidationForm::try_form(form, &request).await {
            Ok(form) => form.into_form(),
            Err(form) => return Err(why_refused(form.forms())),
        };
        let reason = form.cleaned::<String>("reason").unwrap_or_default();
        let body = json!({ "reason": reason });
        let closed = visit
            .send_to_bot(Method::POST, &to_bot(&request, "close"), &body)
            .await;
        closed.map_err(from_bot)?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/reject`.
pub async fn reject(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_with::<TicketRejection>(&request).await?;
        by_bot(&visit, Method::POST, &to_bot(&request, "reject"), body).await?;
        Ok(Done::saying("tr_rejected"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/priority`.
pub async fn change_priority(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_with::<TicketPriority>(&request).await?;
        change_properties(&visit, &request, body).await
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/tags`.
pub async fn change_tags(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_with::<TicketTags>(&request).await?;
        if let Some(removed) = body.remove("removed")
            && let Some(tags) = body.get_mut("tags").and_then(Value::as_array_mut)
        {
            tags.retain(|tag| *tag != removed);
        }
        change_properties(&visit, &request, body).await
    }
    .await;
    answer(&engine, &visit, request, done).await
}

async fn change_properties(
    visit: &Visit,
    request: &Page,
    body: Map<String, Value>,
) -> Result<Done, Failure> {
    let id = named(request, "ticket_id");
    written(async {
        let ticket = path_with("ticket_id", &id)?;
        let body = JsonBody(Value::Object(body));
        tickets::priority_and_tags::change(visit.engine(), visit.member.clone(), ticket, body).await
    })
    .await?;
    Ok(Done::quietly())
}

/// `POST /tickets/inbox/{ticket_id}/lock`.
pub async fn lock(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_with::<TicketLock>(&request).await?;
        let id = named(&request, "ticket_id");
        written(async {
            let ticket = path_with("ticket_id", &id)?;
            let body = Bytes::from(Value::Object(body).to_string());
            tickets::deletion_lock::lock(visit.engine(), visit.member.clone(), ticket, body).await
        })
        .await?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/unlock`.
pub async fn unlock(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "ticket_id");
    let unlocked = written(async {
        let ticket = path_with("ticket_id", &id)?;
        tickets::deletion_lock::unlock(visit.engine(), visit.member.clone(), ticket).await
    })
    .await;
    let done = unlocked.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/unarchive`.
pub async fn unarchive(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "ticket_id");
    let unarchived = written(async {
        let ticket = path_with("ticket_id", &id)?;
        tickets::out_of_archives::unarchive(visit.engine(), visit.member.clone(), ticket).await
    })
    .await;
    let done = unarchived.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/rename`.
pub async fn rename(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<ChannelName>(ChannelName::NAME);
        let form = match ValidationForm::try_form(form, &request).await {
            Ok(form) => form.into_form(),
            Err(form) => return Err(why_refused(form.forms())),
        };
        let name = form.cleaned::<String>("name").unwrap_or_default();
        let id = named(&request, "ticket_id");
        written(async {
            let ticket = path_with("ticket_id", &id)?;
            let body = JsonBody(json!({ "name": name }));
            tickets::channel_name::rename(visit.engine(), visit.member.clone(), ticket, body).await
        })
        .await?;
        Ok(Done::saying("e1_tickets_renamed_toast"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/pins/{list_id}`: in a doing list.
pub async fn pin(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (id, list_id) = (named(&request, "ticket_id"), named(&request, "list_id"));
    let pinned = written(list_pins::pin(&visit, &list_id, MODULE, &id)).await;
    let done = pinned.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/pins/{list_id}/{pin_id}/remove`.
pub async fn unpin(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (list_id, pin_id) = (named(&request, "list_id"), named(&request, "pin_id"));
    let removed = written(list_pins::unpin(&visit, &list_id, &pin_id)).await;
    let done = removed.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

// The prepared answers and the signature.

/// `POST /tickets/macros/{macro_id}`: `new` for one more.
pub async fn save_macro(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (form, mut body) = sent_with::<SavedMacro>(&request).await?;
        form.completes(&mut body);
        let id = named(&request, "macro_id");
        let said = write_macro(&visit, &id, Value::Object(body)).await?;
        Ok(Done::saying(said).closing("macro"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// Writes the macro `macro_id`, and gives what to say.
async fn write_macro(visit: &Visit, macro_id: &str, body: Value) -> Result<&'static str, Failure> {
    let (member, body) = (visit.member.clone(), JsonBody(body));
    if macro_id == NEW {
        written(async { tickets::macros::add(visit.engine(), member, body).await }).await?;
        return Ok("tmac_created");
    }
    written(async {
        let each = path_with("macro_id", macro_id)?;
        tickets::macros::change(visit.engine(), member, each, body).await
    })
    .await?;
    Ok("tmac_updated")
}

/// `POST /tickets/macros/{macro_id}/switch/{state}`: `on` or `off`.
pub async fn switch_macro(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "macro_id");
    let is_on = named(&request, "state") == "on";
    let Some(body) = macros::switched(&visit, &id, is_on).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let done = write_macro(&visit, &id, body).await;
    let done = done.map(|_| Done::quietly().closing("macro"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/macros/{macro_id}/copy`.
pub async fn copy_macro(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "macro_id");
    let Some(body) = macros::copied(&visit, &id).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let done = write_macro(&visit, NEW, body).await;
    let done = done.map(|_| Done::saying("tkm2_duplicated").closing("macro"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/macros/{macro_id}/delete`.
pub async fn remove_macro(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "macro_id");
    let removed = written(async {
        let each = path_with("macro_id", &id)?;
        tickets::macros::remove(visit.engine(), visit.member.clone(), each).await
    })
    .await;
    let done = removed.map(|_| Done::saying("tmac_deleted").closing("macro"));
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/macros/signature/save`.
pub async fn save_signature(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_with::<OwnSignature>(&request).await?;
        let body = JsonBody(Value::Object(body));
        let member = visit.member.clone();
        written(async { tickets::signature::write(visit.engine(), member, body).await }).await?;
        Ok(Done::saying("tmac_sig_saved").closing("macro"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

// Who may not open a ticket, and the transcripts.

/// `POST /tickets/blacklist/new`.
pub async fn add_ban(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (form, mut body) = sent_with::<NewBan>(&request).await?;
        form.completes(&mut body);
        let body = JsonBody(Value::Object(body));
        let member = visit.member.clone();
        written(async { tickets::blacklist::add(visit.engine(), member, body).await }).await?;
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
    let lifted = written(async {
        let account = path_with("user_id", &id)?;
        tickets::blacklist::remove(visit.engine(), visit.member.clone(), account).await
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
    let removed = written(async {
        let transcript = path_with("transcript_id", &id)?;
        tickets::transcripts::remove(visit.engine(), visit.member.clone(), transcript).await
    })
    .await;
    let done = removed.map(|_| Done::quietly().closing("transcript"));
    answer(&engine, &visit, request, done).await
}

// The settings.

/// `POST /tickets/config/save`.
pub async fn save_config(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (form, mut body) = sent_with::<TicketConfig>(&request).await?;
        form.completes(&mut body, &sent_fields(&request));
        let member = Own(visit.member.clone());
        let body = JsonBody(Value::Object(body));
        written(async { tickets::change_settings::change(visit.engine(), member, body).await })
            .await?;
        Ok(Done::saying("e1_tickets_config_saved"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/config/panel`: the bot sends the panel, or that of the kind `typeId`.
/// Nothing changes on the page, whose edits stay.
pub async fn send_panel(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let mut body = Map::new();
    if let Some(kind) = sent_fields(&request).get("typeId") {
        body.insert("typeId".into(), json!(kind));
    }
    let sent = by_bot(&visit, Method::POST, "/tickets/config/send-embed", body).await;
    let address = OpenedPage::of(&visit, &request, PATH).address();
    if let Err(failure) = sent {
        return Ok(refused(&request, failure, &address).await);
    }
    let said = text("e1_tickets_panel_sent");
    if is_from_htmx(&request.headers) {
        return Ok(saying(StatusCode::NO_CONTENT.into_response(), &said));
    }
    success!(request.notices => said);
    Ok(leaving_for(&request, &address))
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
