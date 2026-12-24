//! The cases of the cell.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{Told, here, refusal_with_text, told};
use crate::{BIN, PART, read_bin};
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::Own;
use guild_wellbeing::{
    self as wellbeing,
    formulaires::{
        CaseChange, CaseDocument, CaseNote, CaseOpening, CasePlan, CaseTask, NetworkReferent,
        NoteText, ReporterReply, StepState,
    },
};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::{path_of, path_with},
        forms::htmx_forms::{check_action, refused, with_failure_message},
        page::member_visit::{OwnVisit, Visit, render_page},
        writing::translated_texts::{text, text_with},
    },
    staff::answers::{answer_of_write, by_bot, encoded, named, sent_form_and_values},
};

/// Where the bot takes what is done with the case of the address.
fn case_in_bot(request: &Page, deed: &str) -> String {
    format!("/wellbeing/cases/{}{deed}", encoded(request, "case_id"))
}

/// `POST /wellbeing/cases/new`.
pub async fn open_new_case(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<CaseOpening>(&request).await?;
        let is_from_signal = body.contains_key("signalId");
        let answer = by_bot(&visit, Method::POST, "/wellbeing/cases", body).await?;
        Ok(Told {
            said: Some(text("toast_wb_file_created")),
            event: "wb:case-added",
            detail: json!({ "id": answer["item"]["id"], "fromSignal": is_from_signal }),
        })
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/change`.
pub async fn change_case(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (form, mut body) = sent_form_and_values::<CaseChange>(&request).await?;
        form.completes(&mut body);
        let answer = by_bot(&visit, Method::PATCH, &case_in_bot(&request, ""), body).await?;
        Ok(Told::case_changed(&answer, Some("toast_wb_case_updated")))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/referent`.
pub async fn give_to_network(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (form, mut body) = sent_form_and_values::<NetworkReferent>(&request).await?;
        form.completes(&mut body);
        let said = if body["userId"].is_null() {
            "toast_wb_network_referent_cleared"
        } else {
            "toast_wb_network_referent_set"
        };
        let path = case_in_bot(&request, "/network-referent");
        let answer = by_bot(&visit, Method::PUT, &path, body).await?;
        Ok(Told::case_changed(&answer, Some(said)))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/notes`. Why it is refused isn't told.
pub async fn add_case_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<CaseNote>(&request).await?;
        let path = case_in_bot(&request, "/notes");
        let answer = by_bot(&visit, Method::POST, &path, body).await;
        let answer =
            answer.map_err(|failure| refusal_with_text(failure, "toast_wb_note_failed"))?;
        Ok(Told::case_changed(&answer, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/notes/{note_id}`.
pub async fn correct_case_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<NoteText>(&request).await?;
        let path = case_in_bot(&request, "/notes/") + &encoded(&request, "note_id");
        let answer = by_bot(&visit, Method::PATCH, &path, body).await?;
        Ok(Told::case_changed(&answer, Some("toast_wb_note_edited")))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/reply`.
pub async fn answer_reporter(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let Extension(engine) = visit.engine();
        let case_id = named(&request, "case_id");
        let form = request.form::<ReporterReply>(ReporterReply::NAME);
        let sent = wellbeing::cases::case_follow_up::reply_sent(
            &engine,
            &visit.member,
            case_id,
            form,
            &request,
        );
        let answer = answer_of_write(sent).await?;
        Ok(Told::case_changed(&answer, Some("toast_wb_reply_saved")))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/tasks`.
pub async fn add_case_task(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let Extension(engine) = visit.engine();
        let case_id = named(&request, "case_id");
        let form = request.form::<CaseTask>(CaseTask::NAME);
        let sent =
            wellbeing::cases::case_tasks::add_sent(&engine, &visit.member, case_id, form, &request);
        Ok(Told::case_changed(&answer_of_write(sent).await?, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// The case and the task of the address.
fn task_in(request: &Page) -> Value {
    json!({ "case_id": named(request, "case_id"), "task_id": named(request, "task_id") })
}

/// `POST /wellbeing/cases/{case_id}/tasks/{task_id}`: done, or to do again.
pub async fn tick_case_task(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<StepState>(&request).await?;
        let sent = answer_of_write(async {
            let task = path_of(task_in(&request))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::cases::case_tasks::change(engine, member, task, body).await
        });
        Ok(Told::case_changed(&sent.await?, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/tasks/{task_id}/remove`.
pub async fn remove_case_task(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        check_action(&request).await?;
        let sent = answer_of_write(async {
            let task = path_of(task_in(&request))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::cases::case_tasks::remove(engine, member, task).await
        });
        Ok(Told::case_changed(&sent.await?, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/plan`.
pub async fn apply_case_plan(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<CasePlan>(&request).await?;
        let sent = answer_of_write(async {
            let case = path_with("case_id", &named(&request, "case_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::cases::case_tasks::apply_plan(engine, member, case, body).await
        });
        let answer = sent.await?;
        let added = answer["added"].as_u64().unwrap_or_default().to_string();
        let said = text_with("toast_wb_plan_applied", &[("count", &added)]);
        Ok(Told {
            said: Some(said),
            ..Told::case_changed(&answer, None)
        })
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/documents`.
pub async fn add_case_document(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<CaseDocument>(&request).await?;
        let path = case_in_bot(&request, "/attachments");
        let answer = by_bot(&visit, Method::POST, &path, body).await?;
        Ok(Told::case_changed(
            &answer,
            Some("toast_wb_attachment_added"),
        ))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/documents/{document_id}/remove`.
pub async fn remove_case_document(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        check_action(&request).await?;
        let path = case_in_bot(&request, "/attachments/") + &encoded(&request, "document_id");
        let answer = by_bot(&visit, Method::DELETE, &path, Map::new()).await?;
        Ok(Told::case_changed(&answer, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/{deed}`: what needs no field.
pub async fn act_on_case(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "case_id");
    let deed = named(&request, "deed");
    let (method, deed_in_bot) = match deed.as_str() {
        "extend" => {
            let done = extend_case(&visit, &id).await;
            return Ok(told(&visit, &request, done).await);
        }
        "purge-request" | "purge" => return purge(&engine, &visit, request, &deed).await,
        "resources" => (Method::POST, "/send-resources"),
        "restore" => (Method::POST, "/restore"),
        "delete" => (Method::DELETE, ""),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let path = case_in_bot(&request, deed_in_bot);
    let acted = by_bot(&visit, method, &path, Map::new()).await;
    let done = match deed.as_str() {
        "resources" => {
            acted.map(|answer| Told::case_changed(&answer, Some("toast_wb_resources_sent")))
        }
        "restore" => acted.map(|_| Told {
            said: Some(text("toast_wb_case_restored")),
            event: "wb:case-added",
            detail: json!({ "id": id }),
        }),
        _ => acted
            .map(|_| Told {
                said: Some(text("toast_wb_case_trashed")),
                event: "wb:case-removed",
                detail: json!({ "id": id }),
            })
            .map_err(|failure| refusal_with_text(failure, "toast_wb_delete_failed")),
    };
    Ok(told(&visit, &request, done).await)
}

async fn extend_case(visit: &Visit, id: &str) -> Result<Told, Failure> {
    let sent = answer_of_write(async {
        let case = path_with("case_id", id)?;
        let (engine, member) = (visit.engine(), Own(visit.member.clone()));
        wellbeing::cases::case_follow_up::extend(engine, member, case).await
    });
    let answer = sent.await?;
    Ok(Told::case_changed(&answer, Some("toast_wb_case_extended")))
}

/// Asks to erase a case of the bin before its time, or approves it: the bin again.
async fn purge(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    deed: &str,
) -> Result<Response, Failure> {
    let path = case_in_bot(&request, &format!("/{deed}"));
    if let Err(failure) = by_bot(visit, Method::POST, &path, Map::new()).await {
        return Ok(refused(&request, failure, &here(visit)).await);
    }
    let said = text(if deed == "purge" {
        "toast_wb_case_purged"
    } else {
        "toast_wb_purge_requested"
    });
    let part = read_bin(engine, visit).await?;
    Ok(with_failure_message(
        render_page(request, BIN, None, PART, &part),
        &said,
    ))
}
