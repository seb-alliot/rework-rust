//! Who takes a ticket, what they answer and how it ends.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, json},
        *,
    },
};

use super::{Done, answer, to_bot};
use base_web::response::Failure;
use dashboard_frame::{
    staff::answers::{answer_of_write, by_bot, from_bot, named, sent_fields, sent_form_and_values},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_tickets::{
    self as tickets,
    formulaires::{StaffAnswer, TicketAssignee, TicketClosing, TicketRejection, TicketTransfer},
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, leaving_for, why_refused},
    page::page_links::{link_to, query_of},
};

/// `POST /tickets/inbox/{ticket_id}/{deed}`: what needs no field.
pub async fn act_on_ticket(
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
        "wellbeing" => return transfer_to_wellbeing(&engine, &visit, request).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let acted = by_bot(&visit, Method::POST, &to_bot(&request, &deed), Map::new()).await;
    answer(&engine, &visit, request, acted.map(|_| done)).await
}

/// Into the confidential follow-up of the wellbeing team, whose case opens.
async fn transfer_to_wellbeing(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
) -> Result<Response, Failure> {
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
        let (_, body) = sent_form_and_values::<StaffAnswer>(&request).await?;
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
        let (_, body) = sent_form_and_values::<TicketAssignee>(&request).await?;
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
        let (_, body) = sent_form_and_values::<TicketRejection>(&request).await?;
        by_bot(&visit, Method::POST, &to_bot(&request, "reject"), body).await?;
        Ok(Done::saying("tr_rejected"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/transfer`: into another kind of ticket.
pub async fn transfer(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<TicketTransfer>(&request).await?;
        by_bot(&visit, Method::POST, &to_bot(&request, "transfer"), body).await?;
        Ok(Done::saying("tkx_transferred_toast"))
    }
    .await;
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
    let unarchived = answer_of_write(async {
        let ticket = path_with("ticket_id", &id)?;
        tickets::handling::out_of_archives::unarchive(visit.engine(), visit.member.clone(), ticket)
            .await
    })
    .await;
    let done = unarchived.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}
