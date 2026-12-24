//! The cases of the network and the distress signals.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::from_value, *},
};

use super::here;
use crate::{PART, SIGNALS, cases::network_cases::ShownNote, saved::NetworkNote, signals_of};
use base::common::web::response::Failure;
use guild_core::access::Own;
use guild_wellbeing::{self as wellbeing, formulaires::NoteText};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{check_action, refused, with_failure_message},
        page::member_visit::{OwnVisit, render_page},
        writing::translated_texts::text,
    },
    staff::answers::{answer_of_write, by_bot, encoded, named, sent_form_and_values},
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
    let part = signals_of(&engine, &visit).await?;
    let part = render_page(request, SIGNALS, None, PART, &part);
    Ok(with_failure_message(
        part,
        &text("toast_wb_signal_dismissed"),
    ))
}
