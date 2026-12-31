//! The copy of a case to print.
use runique::{http::request::Request as Page, prelude::*};

use super::here;
use crate::{
    PART, PRINTED_COPY, SIGN_IN_AGAIN,
    cases::printed_copy::{Export, PrintedCopy},
    saved::Status,
};
use base_web::response::Failure;
use dashboard_frame::{
    staff::answers::{answer_of_write, named},
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use guild_core::access::Own;
use guild_wellbeing as wellbeing;
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::htmx_forms::{check_action, refused, telling_script},
    writing::translated_texts::text,
};

/// `POST /wellbeing/cases/{case_id}/print`: `printed_copy.js` writes the answer in a
/// window of its own.
pub async fn print_case(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let export = match export(&visit, &request).await {
        Ok(export) => export,
        Err(failure) if asks_to_sign_in(&failure) => {
            let nothing = StatusCode::NO_CONTENT.into_response();
            let detail = serde_json::Value::Null;
            return Ok(telling_script(nothing, None, "wb:sign-in-again", &detail));
        }
        Err(failure) => return Ok(refused(&request, failure, &here(&visit)).await),
    };
    let status = wellbeing::status::read(visit.engine(), visit.member.clone());
    let (zone, status) = tokio::join!(visit.timezone(&engine), read_answer::<Status>(status));
    let (zone, status) = (zone?, status.ok_or_else(unread)?);
    let printed = PrintedCopy::of(&export, status.words(), &zone);
    Ok(render_page(request, PRINTED_COPY, None, PART, &printed))
}

async fn export(visit: &Visit, request: &Page) -> Result<Export, Failure> {
    let answer = answer_of_write(async {
        let case = path_with("case_id", &named(request, "case_id"))?;
        let (engine, member) = (visit.engine(), Own(visit.member.clone()));
        wellbeing::cases::reading::printing::export(engine, member, case).await
    })
    .await?;
    serde_json::from_value(answer).map_err(|_| unread())
}

fn asks_to_sign_in(failure: &Failure) -> bool {
    matches!(failure, Failure::Refused(_, said) if said["code"] == SIGN_IN_AGAIN)
}

fn unread() -> Failure {
    let why = text("toast_wb_update_failed");
    Failure::refused(StatusCode::BAD_GATEWAY, &why)
}
