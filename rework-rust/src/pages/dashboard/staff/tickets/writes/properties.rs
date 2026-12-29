//! What a ticket carries: its priority, its tags, its name, its lock, its pin.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Done, answer};
use crate::MODULE;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_form_and_values},
    visit::member_visit::OwnVisit,
};
use guild_core::access::Own;
use guild_tickets::{
    self as tickets,
    formulaires::{ChannelName, DeletionLock, Priority, TicketTags},
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, why_refused},
};

/// `POST /tickets/inbox/{ticket_id}/priority`.
pub async fn change_priority(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<Priority>(Priority::NAME);
        let (member, id) = (&visit.member, named(&request, "ticket_id"));
        let changed = tickets::handling::priority_and_tags::change_priority_sent;
        answer_of_write(changed(&engine, member, id, form, &request)).await?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/tags`.
pub async fn change_tags(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_form_and_values::<TicketTags>(&request).await?;
        if let Some(removed) = body.remove("removed")
            && let Some(tags) = body.get_mut("tags").and_then(Value::as_array_mut)
        {
            tags.retain(|tag| *tag != removed);
        }
        let id = named(&request, "ticket_id");
        answer_of_write(async {
            let ticket = path_with("ticket_id", &id)?;
            let member = Own(visit.member.clone());
            let body = JsonBody(Value::Object(body));
            tickets::handling::priority_and_tags::change(visit.engine(), member, ticket, body).await
        })
        .await?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/lock`.
pub async fn lock(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<DeletionLock>(DeletionLock::NAME);
        let (member, id) = (&visit.member, named(&request, "ticket_id"));
        let locked =
            tickets::handling::deletion_lock::lock_sent(&engine, member, id, form, &request);
        answer_of_write(locked).await?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/unlock`.
pub async fn unlock(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "ticket_id");
    let unlocked = answer_of_write(async {
        let ticket = path_with("ticket_id", &id)?;
        tickets::handling::deletion_lock::unlock(visit.engine(), Own(visit.member.clone()), ticket)
            .await
    })
    .await;
    let done = unlocked.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /tickets/inbox/{ticket_id}/rename`.
pub async fn rename(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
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
        answer_of_write(async {
            let ticket = path_with("ticket_id", &id)?;
            let body = JsonBody(json!({ "name": name }));
            tickets::handling::channel_name::rename(
                visit.engine(),
                Own(visit.member.clone()),
                ticket,
                body,
            )
            .await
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
    let pinned = answer_of_write(list_pins::pin(&visit, &list_id, MODULE, &id)).await;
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
    let removed = answer_of_write(list_pins::unpin(&visit, &list_id, &pin_id)).await;
    let done = removed.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}
