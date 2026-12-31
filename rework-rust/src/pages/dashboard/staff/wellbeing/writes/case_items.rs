//! What a case holds: its notes, its tasks, its documents and the answers to who reported
//! it.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Told, refusal_with_text, told};
use base_web::request::JsonBody;
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_form_and_values},
    visit::member_visit::OwnVisit,
};
use guild_core::access::Own;
use guild_wellbeing::{
    self as wellbeing,
    formulaires::{CaseDocument, CaseNote, CasePlan, CaseTask, NoteText, ReporterReply, StepState},
};
use tools::{
    answers::route_answers::{path_of, path_with},
    forms::htmx_forms::check_action,
    writing::translated_texts::text_with,
};

/// `POST /wellbeing/cases/{case_id}/notes`. Why it is refused isn't told.
pub async fn add_case_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<CaseNote>(&request).await?;
        let answer = answer_of_write(async {
            let case = path_with("case_id", &named(&request, "case_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::cases::follow_up::case_notes::add(
                engine,
                member,
                case,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await;
        let answer =
            answer.map_err(|failure| refusal_with_text(failure, "toast_wb_note_failed"))?;
        Ok(Told::case_changed(answer, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/notes/{note_id}`.
pub async fn correct_case_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<NoteText>(&request).await?;
        let answer = answer_of_write(async {
let note = path_of(json!({ "case_id": named(&request, "case_id"), "note_id": named(&request, "note_id") }))?;
let (engine, member) = (visit.engine(), Own(visit.member.clone()));
wellbeing::cases::follow_up::case_notes::correct(engine, member, note, JsonBody(Value::Object(body))).await
}).await?;
        Ok(Told::case_changed(answer, Some("toast_wb_note_edited")))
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
        let sent = wellbeing::cases::follow_up::case_follow_up::reply_sent(
            &engine,
            &visit.member,
            case_id,
            form,
            &request,
        );
        let answer = answer_of_write(sent).await?;
        Ok(Told::case_changed(answer, Some("toast_wb_reply_saved")))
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
        let sent = wellbeing::cases::follow_up::case_tasks::add_sent(
            &engine,
            &visit.member,
            case_id,
            form,
            &request,
        );
        Ok(Told::case_changed(answer_of_write(sent).await?, None))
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
            wellbeing::cases::follow_up::case_tasks::change(engine, member, task, body).await
        });
        Ok(Told::case_changed(sent.await?, None))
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
            wellbeing::cases::follow_up::case_tasks::remove(engine, member, task).await
        });
        Ok(Told::case_changed(sent.await?, None))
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
            wellbeing::cases::apply_plan(engine, member, case, body).await
        });
        let answer = sent.await?;
        let added = answer["added"].as_u64().unwrap_or_default().to_string();
        let said = text_with("toast_wb_plan_applied", &[("count", &added)]);
        Ok(Told {
            said: Some(said),
            ..Told::case_changed(answer, None)
        })
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/documents`.
pub async fn add_case_document(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<CaseDocument>(&request).await?;
        let answer = answer_of_write(async {
            let case = path_with("case_id", &named(&request, "case_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::cases::follow_up::case_documents::add(
                engine,
                member,
                case,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await?;
        Ok(Told::case_changed(
            answer,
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
        let answer = answer_of_write(async {
let document = path_of(json!({ "case_id": named(&request, "case_id"), "attachment_id": named(&request, "document_id") }))?;
let (engine, member) = (visit.engine(), Own(visit.member.clone()));
wellbeing::cases::follow_up::case_documents::remove(engine, member, document).await
}).await?;
        Ok(Told::case_changed(answer, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}
