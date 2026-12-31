//! A case or a file read in place, and a note added.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Followed, ShownNote, TEXTS,
    bot_answers::{Note, Opened, OpenedFile},
    followed, shown_notes,
};
use base_bot::relay::Refusal;
use base_web::{
    request::{InAddress, JsonBody},
    response::Failure,
};
use dashboard_frame::visit::member_visit::{OwnVisit, Visit, render_page};
use guild_core::access::Own;
use guild_wellbeing::{
    cases::reading::opened_case,
    people::{person_file, profile_changes},
};
use tools::{
    answers::{
        refusal_texts,
        route_answers::{path_with, query_in, read_answer_or_why},
    },
    forms::{
        htmx_forms::{check_token, is_from_htmx, refused, with_failure_message},
        htmx_places::filling,
    },
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const PART: &str = "pages/dashboard/moderation/_member_followed.html";

/// The refusal of a session opened too long ago to read the cases.
const SIGN_IN_AGAIN: &str = "WELLBEING_REAUTH";

#[derive(Serialize)]
pub(super) struct Content {
    author: Option<String>,
    summary: String,
    notes: Vec<ShownNote>,
}

/// What `_member_followed.html` draws: one of them.
#[derive(Default, Serialize)]
pub(super) struct Part {
    here: String,
    must_sign_in: bool,
    case: Option<Followed>,
    /// The notes of the file, once asked.
    notes: Option<Vec<ShownNote>>,
    /// The note just written, under those.
    added: Option<ShownNote>,
    text: Option<&'static Texts>,
}

pub(super) fn asks_to_sign_in(refusal: &Refusal) -> bool {
    refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
}

fn draw(request: Page, here: String, part: Part) -> Response {
    let part = Part {
        here,
        text: Some(kept_texts(TEXTS)),
        ..part
    };
    render_page(request, PART, None, "part", &part)
}

/// Asks to sign in again, whatever was to be drawn.
fn sign_in_again(request: Page, here: String) -> Response {
    let part = Part {
        must_sign_in: true,
        ..Default::default()
    };
    filling("#wellbeing-sign-in", draw(request, here, part))
}

/// The part made from what was `read`, or why there is none.
pub(super) fn answer<T>(
    request: Page,
    here: String,
    read: Result<T, Refusal>,
    part: impl FnOnce(T) -> Part,
) -> Result<Response, Failure> {
    match read {
        Ok(read) => Ok(draw(request, here, part(read))),
        Err(refusal) if asks_to_sign_in(&refusal) => Ok(sign_in_again(request, here)),
        Err(refusal) => Err(refusal_texts::refused_saying(refusal, |_| {
            text("toast_wb_load_failed")
        })),
    }
}

/// `GET /members/{user_id}/case/wellbeing/cases/{case_id}`: what a case holds.
pub async fn open_case(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some((_, here)) = followed(&visit, &request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&here).into_response());
    }
    let id = request.part("case_id").to_string();
    let (zone, opened) = tokio::join!(
        visit.timezone(&engine),
        read_answer_or_why::<Opened>(async {
            let (case, wanted) = (path_with("case_id", &id)?, query_in("/case")?);
            opened_case::read(visit.engine(), visit.member.clone(), case, wanted).await
        })
    );
    let zone = zone?;
    answer(request, here, opened, |Opened { item }| Part {
        case: Some(Followed {
            content: Some(Content {
                author: item.created_by_name,
                summary: item.summary,
                notes: shown_notes(item.notes, &zone),
            }),
            ..item.header.shown(&zone)
        }),
        ..Default::default()
    })
}

/// `GET /members/{user_id}/case/wellbeing/notes`: those of their file.
pub async fn open_notes(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some((id, here)) = followed(&visit, &request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&here).into_response());
    }
    let (zone, opened) = tokio::join!(
        visit.timezone(&engine),
        read_answer_or_why::<OpenedFile>(async {
            let person = path_with("subject_user_id", &id)?;
            person_file::read(visit.engine(), visit.member.clone(), person).await
        })
    );
    let zone = zone?;
    answer(request, here, opened, |OpenedFile { profile }| Part {
        notes: Some(shown_notes(
            profile.map(|file| file.notes).unwrap_or_default(),
            &zone,
        )),
        ..Default::default()
    })
}

/// `POST /members/{user_id}/case/wellbeing/notes`: a note on them. The page only
/// takes it when it shows the others: `revealed` is sent with them. Sealing it needs
/// the file it goes in, so the route checks and writes it, not a Runique form.
pub async fn add_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    #[derive(Deserialize)]
    struct Added {
        note: Note,
    }
    check_token(&request)?;
    let Some((id, here)) = followed(&visit, &request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let sent = |name: &str| {
        let sent = request.prisme.checked_data()?.get(name)?;
        Some(sent.trim().to_string())
    };
    let is_revealed = sent("revealed").is_some();
    let body: Value = json!({
        "content": sent("content"),
        "subjectName": sent("subjectName"),
        "sensitive": sent("sensitive").is_some(),
    });
    let added = read_answer_or_why::<Added>(async {
        let member = Own(visit.member.clone());
        let subject = path_with("subject_user_id", &id)?;
        profile_changes::add_note(visit.engine(), member, subject, JsonBody(body)).await
    })
    .await;
    let is_from_htmx = is_from_htmx(&request.headers);
    let note = match added {
        Ok(added) => added.note,
        Err(refusal) if is_from_htmx && asks_to_sign_in(&refusal) => {
            return Ok(sign_in_again(request, here));
        }
        Err(refusal) => {
            let why = refusal_texts::refused_by_bot(refusal);
            return Ok(refused(&request, why, &here).await);
        }
    };
    let said = text("toast_wb_note_saved");
    if !is_from_htmx {
        success!(request.notices => said);
        return Ok(Redirect::to(&here).into_response());
    }
    if !is_revealed {
        return Ok(with_failure_message(
            StatusCode::NO_CONTENT.into_response(),
            &said,
        ));
    }
    let zone = visit.timezone(&engine).await?;
    let part = Part {
        added: Some(note.shown(&zone)),
        ..Default::default()
    };
    Ok(with_failure_message(draw(request, here, part), &said))
}
