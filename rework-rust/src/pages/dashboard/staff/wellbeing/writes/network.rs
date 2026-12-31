//! The cases of the network and the distress signals.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_value},
        *,
    },
};

use super::here;
use crate::{cases::network_cases::ShownNote, saved::NetworkNote, show_signals};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_form_and_values},
    visit::member_visit::{OwnVisit, render_page},
};
use guild_core::access::Own;
use guild_wellbeing::{self as wellbeing, formulaires::NoteText};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, refused, with_failure_message},
    writing::translated_texts::text,
};

const NOTE: &str = "pages/dashboard/staff/_wellbeing_network_note.html";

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
        let (_, body) = sent_form_and_values::<NoteText>(&request).await?;
        answer_of_write(async {
            let case = path_with("case_id", &named(&request, "case_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::cases::network::network_changes::add_note(
                engine,
                member,
                case,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await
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
    Ok(with_failure_message(part, &text("toast_wb_note_saved")))
}

/// `POST /wellbeing/signals/{signal_id}/dismiss`: the signals still to look at.
pub async fn dismiss_signal(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = async {
        check_action(&request).await?;
        let dismissed = answer_of_write(async {
            let signal = path_with("signal_id", &named(&request, "signal_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::setup::help::dismiss_signal(engine, member, signal).await
        });
        dismissed.await
    };
    if let Err(failure) = sent.await {
        return Ok(refused(&request, failure, &here(&visit)).await);
    }
    let part = show_signals(&engine, &visit, request).await?;
    Ok(with_failure_message(
        part,
        &text("toast_wb_signal_dismissed"),
    ))
}
