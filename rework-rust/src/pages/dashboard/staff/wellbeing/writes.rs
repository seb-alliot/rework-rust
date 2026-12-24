//! What is written from the page of the cell. The bot does what a member, a channel or
//! its own memory has to hear of; the rest is written here. Each of them checks by itself
//! who may write, seals the texts and keeps the journal.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, from_value, json},
        *,
    },
    success,
};

use super::{
    Asked, BIN, NAME, PART, PATH, SIGNALS, TEMPLATE, bin_of,
    customization::{Block, Blocks},
    network_cases::ShownNote,
    page_of,
    resources::Help,
    saved::{Customization, NetworkNote, Resource, Status},
    signals_of, texts,
};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::wellbeing::{
        BoardStep, CaseChange, CaseDocument, CaseNote, CaseOpening, CasePlan, CaseStep,
        CellSettings, EmergencyReading, HelpPanel, HelpResources, LongerNote, NetworkReferent,
        NoteText, OwnCategories, OwnCrisisTasks, OwnNoteTemplates, OwnPlans, OwnTags, PersonNote,
        PersonTags, ReporterAnswer, StepState, WordsImport,
    },
    guild::{access::Own, wellbeing},
    pages::dashboard::{
        shared::{
            htmx_forms::{
                check_action, check_token, is_from_htmx, leaving_for, refused, saved, saying,
                telling_script,
            },
            member_visit::{OwnVisit, Visit, render_page},
            page_links::{link_to, query_of},
            route_answers::{path_of, path_with, read_answer_or_why},
            translated_texts::{Texts, date_and_time, text, text_with, texts as translated},
        },
        staff::answers::{by_bot, encoded, from_bot, named, sent_fields, sent_with, written},
    },
};

const NOTE: &str = "pages/dashboard/staff/_wellbeing_network_note.html";
const COLUMNS: &str = "pages/dashboard/staff/_wellbeing_columns.html";
const RESOURCES: &str = "pages/dashboard/staff/_wellbeing_resources.html";
const BLOCKS: &str = "pages/dashboard/staff/_wellbeing_blocks.html";

/// What a write tells the scripts of the page, which read again what it changed.
struct Told {
    said: Option<String>,
    event: &'static str,
    detail: Value,
}

impl Told {
    /// The case the write answered, as its line and its card show it.
    fn case_changed(answer: &Value, said: Option<&str>) -> Self {
        let item = &answer["item"];
        Self {
            said: said.map(text),
            event: "wb:case-changed",
            detail: json!({
                "id": item["id"],
                "status": item["status"],
                "stage": item["stage"],
                "updatedAt": item["updatedAt"],
                "reviewAt": item["reviewAt"],
                "source": item["source"],
                "assigneeId": item["assigneeId"],
            }),
        }
    }

    fn person_changed(id: &str, said: Option<&str>) -> Self {
        Self {
            said: said.map(text),
            event: "wb:person-changed",
            detail: json!({ "id": id }),
        }
    }
}

fn here(visit: &Visit) -> String {
    link_to(visit.guild_id(), PATH)
}

/// Nothing to swap: the scripts hear of what was done.
async fn told(visit: &Visit, request: &Page, done: Result<Told, Failure>) -> Response {
    let here = here(visit);
    let told = match done {
        Ok(told) => told,
        Err(failure) => return refused(request, failure, &here).await,
    };
    if !is_from_htmx(&request.headers) {
        if let Some(said) = told.said {
            success!(request.notices => said);
        }
        return leaving_for(request, &here);
    }
    let nothing = StatusCode::NO_CONTENT.into_response();
    telling_script(nothing, told.said.as_deref(), told.event, &told.detail)
}

/// The refusal in the words of the page instead of the reason.
fn said_as(failure: Failure, key: &str) -> Failure {
    match failure {
        Failure::Refused(status, _) => Failure::refused(status, &text(key)),
        failure => failure,
    }
}

// The cases.

/// Where the bot takes what is done with the case of the address.
fn case_in_bot(request: &Page, deed: &str) -> String {
    format!("/wellbeing/cases/{}{deed}", encoded(request, "case_id"))
}

/// `POST /wellbeing/cases/new`.
pub async fn open_new_case(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_with::<CaseOpening>(&request).await?;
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
        let (form, mut body) = sent_with::<CaseChange>(&request).await?;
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
        let (form, mut body) = sent_with::<NetworkReferent>(&request).await?;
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
        let (_, body) = sent_with::<CaseNote>(&request).await?;
        let path = case_in_bot(&request, "/notes");
        let answer = by_bot(&visit, Method::POST, &path, body).await;
        let answer = answer.map_err(|failure| said_as(failure, "toast_wb_note_failed"))?;
        Ok(Told::case_changed(&answer, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/notes/{note_id}`.
pub async fn correct_case_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_with::<NoteText>(&request).await?;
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
        let (_, body) = sent_with::<ReporterAnswer>(&request).await?;
        let sent = written(async {
            let case = path_with("case_id", &named(&request, "case_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::case_follow_up::reply(engine, member, case, body).await
        });
        let answer = sent.await?;
        Ok(Told::case_changed(&answer, Some("toast_wb_reply_saved")))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/tasks`.
pub async fn add_case_task(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_with::<CaseStep>(&request).await?;
        let sent = written(async {
            let case = path_with("case_id", &named(&request, "case_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::case_tasks::add(engine, member, case, body).await
        });
        Ok(Told::case_changed(&sent.await?, None))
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
        let (_, body) = sent_with::<StepState>(&request).await?;
        let sent = written(async {
            let task = path_of(task_in(&request))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::case_tasks::change(engine, member, task, body).await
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
        let sent = written(async {
            let task = path_of(task_in(&request))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::case_tasks::remove(engine, member, task).await
        });
        Ok(Told::case_changed(&sent.await?, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/cases/{case_id}/plan`.
pub async fn apply_case_plan(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_with::<CasePlan>(&request).await?;
        let sent = written(async {
            let case = path_with("case_id", &named(&request, "case_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::case_tasks::apply_plan(engine, member, case, body).await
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
        let (_, body) = sent_with::<CaseDocument>(&request).await?;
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
            .map_err(|failure| said_as(failure, "toast_wb_delete_failed")),
    };
    Ok(told(&visit, &request, done).await)
}

async fn extend_case(visit: &Visit, id: &str) -> Result<Told, Failure> {
    let sent = written(async {
        let case = path_with("case_id", id)?;
        let (engine, member) = (visit.engine(), Own(visit.member.clone()));
        wellbeing::case_follow_up::extend(engine, member, case).await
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
    let part = bin_of(engine, visit).await?;
    Ok(saying(render_page(request, BIN, None, PART, &part), &said))
}

// The cases of the network and the distress signals.

/// `POST /wellbeing/network/{case_id}/notes`: the note, below the others.
pub async fn add_network_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    #[derive(Deserialize)]
    struct Added {
        note: NetworkNote,
    }
    let sent = async {
        let (_, body) = sent_with::<NoteText>(&request).await?;
        let case = encoded(&request, "case_id");
        let path = format!("/wellbeing/network/cases/{case}/notes");
        by_bot(&visit, Method::POST, &path, body).await
    };
    let answer = match sent.await {
        Ok(answer) => answer,
        Err(failure) => return Ok(refused(&request, failure, &here(&visit)).await),
    };
    let zone = visit.timezone(&engine).await?;
    let Ok(Added { note }) = from_value(answer) else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let note = ShownNote::of(note, &zone);
    let part = render_page(request, NOTE, None, "note", &note);
    Ok(saying(part, &text("toast_wb_note_saved")))
}

/// `POST /wellbeing/signals/{signal_id}/dismiss`: the signals still to look at.
pub async fn dismiss_signal(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = async {
        check_action(&request).await?;
        let dismissed = written(async {
            let signal = path_with("signal_id", &named(&request, "signal_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::help::dismiss_signal(engine, member, signal).await
        });
        dismissed.await
    };
    if let Err(failure) = sent.await {
        return Ok(refused(&request, failure, &here(&visit)).await);
    }
    let part = signals_of(&engine, &visit).await?;
    let part = render_page(request, SIGNALS, None, PART, &part);
    Ok(saying(part, &text("toast_wb_signal_dismissed")))
}

// The people the cell follows.

/// `POST /wellbeing/profiles/{user_id}/tags`.
pub async fn tag_person(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let id = named(&request, "user_id");
    let done = async {
        let (form, mut body) = sent_with::<PersonTags>(&request).await?;
        form.completes(&mut body);
        let sent = written(async {
            let person = path_with("subject_user_id", &id)?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::profile_changes::write_tags(engine, member, person, body).await
        });
        sent.await?;
        Ok(Told::person_changed(&id, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/profiles/{user_id}/notes`. Who just wrote a sensitive note still
/// reads it: the script is told which one it is.
pub async fn add_person_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let id = named(&request, "user_id");
    let done = async {
        let (_, body) = sent_with::<PersonNote>(&request).await?;
        let is_sensitive = body["sensitive"] == true;
        let sent = written(async {
            let person = path_with("subject_user_id", &id)?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::profile_changes::add_note(engine, member, person, body).await
        });
        let answer = sent.await?;
        let mut told = Told::person_changed(&id, Some("toast_wb_note_saved"));
        if is_sensitive {
            told.detail["revealed"] = answer["note"]["id"].clone();
        }
        Ok(told)
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// The person and the note of the address.
fn note_in(request: &Page) -> Value {
    json!({
        "subject_user_id": named(request, "user_id"),
        "note_id": named(request, "note_id"),
    })
}

/// `POST /wellbeing/profiles/{user_id}/notes/{note_id}/extend`.
pub async fn extend_person_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let id = named(&request, "user_id");
    let done = async {
        let (_, body) = sent_with::<LongerNote>(&request).await?;
        let sent = written(async {
            let note = path_of(note_in(&request))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::profile_changes::extend_note(engine, member, note, body).await
        });
        sent.await?;
        let said = Some("toast_wb_profile_note_extended");
        Ok(Told::person_changed(&id, said))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/profiles/{user_id}/notes/{note_id}/delete`.
pub async fn delete_person_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let id = named(&request, "user_id");
    let done = async {
        check_action(&request).await?;
        let sent = written(async {
            let note = path_of(note_in(&request))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::profile_changes::remove_note(engine, member, note).await
        });
        sent.await?;
        Ok(Told::person_changed(
            &id,
            Some("toast_wb_profile_note_deleted"),
        ))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

// The steps of the board.

/// What `COLUMNS` shows: the board with the steps as they are now.
#[derive(Serialize)]
struct ColumnsPart {
    board: super::Board,
    here: String,
    text: Texts,
}

async fn status_of(visit: &Visit) -> Result<Status, Failure> {
    let status = wellbeing::status::read(visit.engine(), visit.member.clone());
    read_answer_or_why(status).await.map_err(from_bot)
}

/// The steps of the board once `change` is made to them. They are read again first: the
/// route takes the whole list.
async fn write_steps(
    visit: &Visit,
    request: Page,
    change: impl FnOnce(&mut Vec<Value>),
) -> Result<Response, Failure> {
    let saved = async {
        let status = status_of(visit).await?;
        let steps = status.board_columns.iter();
        let mut steps: Vec<Value> = steps
            .map(|step| json!({ "id": step.id, "label": step.label }))
            .collect();
        change(&mut steps);
        let sent = written(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(json!({ "columns": steps }));
            wellbeing::customization_changes::write_columns(engine, member, body).await
        });
        sent.await?;
        status_of(visit).await
    };
    let status = match saved.await {
        Ok(status) => status,
        Err(failure) => return Ok(refused(&request, failure, &here(visit)).await),
    };
    let part = ColumnsPart {
        board: super::Board::of(&status),
        here: here(visit),
        text: translated(texts::TEXTS),
    };
    let part = render_page(request, COLUMNS, None, PART, &part);
    let said = text("toast_wb_board_saved");
    // The cases of a step taken away are back under their status.
    let nothing = json!({});
    Ok(telling_script(
        part,
        Some(&said),
        "wb:steps-changed",
        &nothing,
    ))
}

/// The label of a step, or the refusal; `None` when it is left empty.
async fn step_label(request: &Page) -> Result<Option<Value>, Failure> {
    let (_, mut body) = sent_with::<BoardStep>(request).await?;
    let label = body.remove("label");
    Ok(label.filter(|label| label.as_str().is_some_and(|label| !label.trim().is_empty())))
}

/// `POST /wellbeing/columns/new`.
pub async fn add_step(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let label = match step_label(&request).await {
        Ok(Some(label)) => label,
        Ok(None) => return Ok(StatusCode::NO_CONTENT.into_response()),
        Err(failure) => return Ok(refused(&request, failure, &here(&visit)).await),
    };
    let add = |steps: &mut Vec<Value>| steps.push(json!({ "label": label }));
    write_steps(&visit, request, add).await
}

/// `POST /wellbeing/columns/{column_id}`: its name. The route would drop a step
/// without any.
pub async fn rename_step(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let id = named(&request, "column_id");
    let label = match step_label(&request).await {
        Ok(Some(label)) => label,
        Ok(None) => return Ok(StatusCode::NO_CONTENT.into_response()),
        Err(failure) => return Ok(refused(&request, failure, &here(&visit)).await),
    };
    let rename = |steps: &mut Vec<Value>| {
        for step in steps.iter_mut().filter(|step| step["id"] == id.as_str()) {
            step["label"] = label.clone();
        }
    };
    write_steps(&visit, request, rename).await
}

/// `POST /wellbeing/columns/{column_id}/remove`.
pub async fn remove_step(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    if let Err(failure) = check_action(&request).await {
        return Ok(refused(&request, failure, &here(&visit)).await);
    }
    let id = named(&request, "column_id");
    let remove = |steps: &mut Vec<Value>| steps.retain(|step| step["id"] != id.as_str());
    write_steps(&visit, request, remove).await
}

// What the cell hands to who needs help.

/// What `RESOURCES` shows.
#[derive(Serialize)]
struct ResourcesPart {
    help: Help,
    here: String,
    text: Texts,
}

/// `POST /wellbeing/resources/save`: the list as it was kept, trimmed and without the
/// nameless ones.
pub async fn save_resources(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    #[derive(Deserialize)]
    struct Kept {
        resources: Vec<Resource>,
    }
    let kept = async {
        let (_, body) = sent_with::<HelpResources>(&request).await?;
        let sent = read_answer_or_why::<Kept>(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::help::write_resources(engine, member, body).await
        });
        sent.await.map_err(from_bot)
    };
    let kept = match kept.await {
        Ok(kept) => kept,
        Err(failure) => return Ok(refused(&request, failure, &here(&visit)).await),
    };
    let part = ResourcesPart {
        help: Help::of(kept.resources),
        here: here(&visit),
        text: translated(texts::TEXTS),
    };
    let part = render_page(request, RESOURCES, None, PART, &part);
    Ok(saying(part, &text("toast_wb_resources_saved")))
}

/// `POST /wellbeing/panel`: the bot posts the message in the channel.
pub async fn post_panel(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let sent = async {
        let (_, body) = sent_with::<HelpPanel>(&request).await?;
        by_bot(&visit, Method::POST, "/wellbeing/report-panel", body).await
    };
    match sent.await {
        Ok(_) if is_from_htmx(&request.headers) => saying(
            StatusCode::NO_CONTENT.into_response(),
            &text("toast_wb_panel_posted"),
        ),
        Ok(_) => leaving_for(&request, &here(&visit)),
        Err(failure) => refused(&request, failure, &here(&visit)).await,
    }
}

// What the cell words for itself.

/// What `BLOCKS` shows.
#[derive(Serialize)]
struct BlocksPart {
    blocks: Blocks,
    here: String,
    /// The block that sent the form takes its place, the others go where they are.
    out_of_band: bool,
    text: Texts,
}

/// The `blocks` as they were kept, or why they weren't.
async fn redrawn(
    visit: &Visit,
    request: Page,
    sent: impl Future<Output = Result<Value, Failure>>,
    blocks: Vec<Block>,
    out_of_band: bool,
    said: &str,
) -> Response {
    let customization = match sent.await {
        Ok(mut answer) => answer["customization"].take(),
        Err(failure) => return refused(&request, failure, &here(visit)).await,
    };
    let Ok(saved) = from_value::<Customization>(customization) else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let part = BlocksPart {
        blocks: Blocks::of(saved, blocks),
        here: here(visit),
        out_of_band,
        text: translated(texts::TEXTS),
    };
    let part = render_page(request, BLOCKS, None, PART, &part);
    telling_script(part, Some(&text(said)), "wb:words-changed", &json!({}))
}

async fn keep_words(visit: &Visit, body: Map<String, Value>) -> Result<Value, Failure> {
    let sent = written(async {
        let (engine, member) = (visit.engine(), Own(visit.member.clone()));
        let body = JsonBody(Value::Object(body));
        wellbeing::customization_changes::write(engine, member, body).await
    });
    sent.await
}

/// `POST /wellbeing/custom/{block}`.
pub async fn save_words(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let Some(block) = Block::named(&named(&request, "block")) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let body = match block {
        Block::Categories => sent_with::<OwnCategories>(&request)
            .await
            .map(|sent| sent.1),
        Block::Tags => sent_with::<OwnTags>(&request).await.map(|sent| sent.1),
        Block::CrisisTasks => sent_with::<OwnCrisisTasks>(&request)
            .await
            .map(|sent| sent.1),
        Block::TaskPlans => sent_with::<OwnPlans>(&request).await.map(|sent| sent.1),
        Block::NoteTemplates => sent_with::<OwnNoteTemplates>(&request)
            .await
            .map(|sent| sent.1),
    };
    let sent = async { keep_words(&visit, body?).await };
    let blocks = vec![block];
    redrawn(
        &visit,
        request,
        sent,
        blocks,
        false,
        "toast_wb_custom_saved",
    )
    .await
}

/// `POST /wellbeing/custom/crisisTasks/usual`: the steps of the bot again.
pub async fn use_usual_steps(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let checked = check_token(&request);
    let sent = async {
        checked?;
        let none = Map::from_iter([("crisisTasks".to_owned(), json!([]))]);
        keep_words(&visit, none).await
    };
    let blocks = vec![Block::CrisisTasks];
    redrawn(
        &visit,
        request,
        sent,
        blocks,
        false,
        "toast_wb_custom_saved",
    )
    .await
}

/// `POST /wellbeing/custom/import`: the words of another cell of the network.
pub async fn import_words(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let (body, blocks) = match sent_with::<WordsImport>(&request).await {
        Ok((_, body)) => {
            let kinds = body["kinds"].as_array().into_iter().flatten();
            let blocks = kinds.filter_map(|kind| Block::named(kind.as_str()?));
            let blocks = blocks.collect();
            (Ok(body), blocks)
        }
        Err(failure) => (Err(failure), Vec::new()),
    };
    let sent = async {
        let body = JsonBody(Value::Object(body?));
        let sent = written(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::customization_changes::import(engine, member, body).await
        });
        sent.await
    };
    redrawn(
        &visit,
        request,
        sent,
        blocks,
        true,
        "toast_wb_custom_imported",
    )
    .await
}

// The emergency accesses and the settings.

/// The page once `done`, whose form picks the parts that changed.
async fn page_after(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<String, Failure>,
) -> Result<Response, Failure> {
    let said = match done {
        Ok(said) => said,
        Err(failure) => return Ok(refused(&request, failure, &here(visit)).await),
    };
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        return Ok(leaving_for(&request, &here(visit)));
    }
    let Some((shell, page)) = page_of(engine, visit, &Asked::default()).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let page = render_page(request, TEMPLATE, Some(&shell), NAME, &page);
    Ok(saying(page, &said))
}

/// `POST /wellbeing/access/ask`: the direction reads the cases for a while, at once or
/// after someone else approved it.
pub async fn ask_access(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = async {
        let (_, body) = sent_with::<EmergencyReading>(&request).await?;
        by_bot(&visit, Method::POST, "/wellbeing/break-glass", body).await
    };
    let done = match asked.await {
        Ok(answer) if answer["pending"] == true => Ok(text("toast_wb_break_glass_pending")),
        // The cases open: the whole page is another one.
        Ok(_) => {
            success!(request.notices => text("toast_wb_break_glass_on"));
            return Ok(leaving_for(&request, &here(&visit)));
        }
        Err(failure) => Err(failure),
    };
    page_after(&engine, &visit, request, done).await
}

/// Where the bot takes what is done with the access of the address.
fn access_in_bot(request: &Page, deed: &str) -> String {
    let access = encoded(request, "access_id");
    format!("/wellbeing/break-glass/{access}/{deed}")
}

/// `POST /wellbeing/access/{access_id}/end`.
pub async fn end_access(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let ended = async {
        check_action(&request).await?;
        let path = access_in_bot(&request, "end");
        by_bot(&visit, Method::POST, &path, Map::new()).await
    };
    let done = ended.await.map(|_| text("toast_wb_bg_ended"));
    // Their own: the cases they were reading leave the page.
    if let Ok(said) = &done
        && sent_fields(&request).contains_key("was_open")
    {
        success!(request.notices => said);
        return Ok(leaving_for(&request, &here(&visit)));
    }
    page_after(&engine, &visit, request, done).await
}

/// `POST /wellbeing/access/{access_id}/decide/{answer}`: `approve` or `reject`.
pub async fn decide_access(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let approve = match named(&request, "answer").as_str() {
        "approve" => true,
        "reject" => false,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let decided = async {
        check_action(&request).await?;
        let body = Map::from_iter([("approve".to_owned(), json!(approve))]);
        let path = access_in_bot(&request, "decide");
        by_bot(&visit, Method::POST, &path, body).await
    };
    let done = decided.await.map(|_| text("toast_wb_decided"));
    page_after(&engine, &visit, request, done).await
}

/// `POST /wellbeing/dissolution/cancel`: the cell stays on.
pub async fn cancel_dissolution(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let cancelled = async {
        check_action(&request).await?;
        let path = "/wellbeing/dissolution/cancel";
        by_bot(&visit, Method::POST, path, Map::new()).await
    };
    let done = cancelled.await;
    let done = done.map(|_| text("toast_wb_dissolution_cancelled"));
    page_after(&engine, &visit, request, done).await
}

/// `POST /wellbeing/access-review`: the owner confirms who reads the cases.
pub async fn confirm_accesses(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let confirmed = async {
        check_action(&request).await?;
        let sent = written(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::settings::confirm_accesses(engine, member).await
        });
        sent.await
    };
    let done = confirmed.await;
    let done = done.map(|_| text("toast_wb_review_confirmed"));
    page_after(&engine, &visit, request, done).await
}

/// `POST /wellbeing/config`. Its tabs and what each of them holds follow the settings:
/// the page opens again.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let kept = async {
        let (form, mut body) = sent_with::<CellSettings>(&request).await?;
        form.completes(&mut body);
        by_bot(&visit, Method::PUT, "/wellbeing/config", body).await
    };
    let settings = format!("{}{}", here(&visit), query_of(&[("tab", "settings")]));
    let answer = match kept.await {
        Ok(answer) => answer,
        Err(failure) => return Ok(refused(&request, failure, &settings).await),
    };
    // Turned off, the cell waits a day before it goes.
    let ends_at = answer["config"]["dissolutionAt"].as_str();
    let ends_at = ends_at.and_then(|date| date.parse::<DateTime<Utc>>().ok());
    let is_on = sent_fields(&request).contains_key("enabled");
    let said = match ends_at.filter(|_| !is_on) {
        Some(date) => {
            let zone = visit.timezone(&engine).await?;
            let date = date_and_time(&date, &zone);
            text_with("toast_wb_dissolution_scheduled", &[("date", &date)])
        }
        None => text("toast_wb_config_saved"),
    };
    success!(request.notices => said);
    // No edit is left to lose: the browser leaves without asking.
    Ok(saved(leaving_for(&request, &settings)))
}
