//! Who takes a ticket, what they answer and how it ends.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Done, answer};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_fields, sent_form_and_values},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::access::Own;
use guild_tickets::{
    formulaires::{StaffAnswer, TicketAssignee, TicketClosing, TicketRejection, TicketTransfer},
    handling::{after_closing, assignment, out_of_archives, requests, staff_message, ticket_steps},
};
use guild_wellbeing::cases::new_case;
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
    let id = named(&request, "ticket_id");
    let acted = answer_of_write(async {
        let (engine, member) = (visit.engine(), Own(visit.member.clone()));
        let ticket = path_with("ticket_id", &id)?;
        match deed.as_str() {
            "claim" => ticket_steps::claim(engine, member, ticket).await,
            "reopen" => ticket_steps::reopen(engine, member, ticket).await,
            "archive" => after_closing::archive(engine, member, ticket).await,
            "delete" => after_closing::delete(engine, member, ticket).await,
            "restore" => after_closing::restore(engine, member, ticket).await,
            _ => requests::approve(engine, member, ticket).await,
        }
    });
    let acted = Box::pin(acted).await;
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
    let sent = answer_of_write(async {
        let (engine, member) = (visit.engine(), Own(visit.member.clone()));
        new_case::from_ticket(engine, member, JsonBody(body)).await
    });
    let case = match sent.await {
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
        let id = named(&request, "ticket_id");
        answer_of_write(async {
            let member = Own(visit.member.clone());
            let ticket = path_with("ticket_id", &id)?;
            staff_message::send(
                visit.engine(),
                member,
                ticket,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await?;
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
        let id = named(&request, "ticket_id");
        answer_of_write(async {
            let member = Own(visit.member.clone());
            let ticket = path_with("ticket_id", &id)?;
            assignment::assign(
                visit.engine(),
                member,
                ticket,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await?;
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
        match ValidationForm::try_form(form, &request).await {
            Ok(_) => {}
            Err(form) => return Err(why_refused(form.forms())),
        }
        let id = named(&request, "ticket_id");
        answer_of_write(async {
            let member = Own(visit.member.clone());
            ticket_steps::close(visit.engine(), member, path_with("ticket_id", &id)?).await
        })
        .await?;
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
        let id = named(&request, "ticket_id");
        answer_of_write(async {
            let member = Own(visit.member.clone());
            let ticket = path_with("ticket_id", &id)?;
            requests::reject(
                visit.engine(),
                member,
                ticket,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await?;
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
        let id = named(&request, "ticket_id");
        answer_of_write(async {
            let member = Own(visit.member.clone());
            let ticket = path_with("ticket_id", &id)?;
            ticket_steps::transfer(
                visit.engine(),
                member,
                ticket,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await?;
        Ok(Done::saying("tkx_transferred_toast"))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/unarchive`.
pub async fn unarchive(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "ticket_id");
    let unarchived = answer_of_write(async {
        let ticket = path_with("ticket_id", &id)?;
        out_of_archives::unarchive(visit.engine(), Own(visit.member.clone()), ticket).await
    })
    .await;
    let done = unarchived.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}
