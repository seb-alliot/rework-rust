//! The emergency accesses and the settings.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use super::here;
use crate::{Asked, show};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_fields, sent_form_and_values},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::access::Own;
use guild_wellbeing::{
    self as wellbeing,
    formulaires::{CellSettings, EmergencyReading},
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{
        check_action, is_from_htmx, leaving_for, refused, saved_form, with_failure_message,
    },
    page::page_links::query_of,
    writing::translated_texts::{date_and_time, text, text_with},
};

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
    let asked = Asked::default();
    let shown = show(engine, visit, request, &asked).await?;
    Ok(with_failure_message(shown, &said))
}

/// `POST /wellbeing/access/ask`: the direction reads the cases for a while, at once or
/// after someone else approved it.
pub async fn ask_access(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = async {
        let (_, body) = sent_form_and_values::<EmergencyReading>(&request).await?;
        answer_of_write(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::oversight::emergency_requests::ask(
                engine,
                member,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await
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

/// `POST /wellbeing/access/{access_id}/end`.
pub async fn end_access(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let ended = async {
        check_action(&request).await?;
        answer_of_write(async {
            let access = path_with("log_id", &named(&request, "access_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::oversight::emergency_requests::end(engine, member, access).await
        })
        .await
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
        answer_of_write(async {
            let access = path_with("log_id", &named(&request, "access_id"))?;
            let body = JsonBody(json!({ "approve": approve }));
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::oversight::emergency_requests::decide(engine, member, access, body).await
        })
        .await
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
        answer_of_write(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::setup::closing::cancel(engine, member).await
        })
        .await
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
        let sent = answer_of_write(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::setup::settings::confirm_accesses(engine, member).await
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
        let (form, mut body) = sent_form_and_values::<CellSettings>(&request).await?;
        form.completes(&mut body);
        answer_of_write(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::setup::cell_settings::write(engine, member, JsonBody(Value::Object(body)))
                .await
        })
        .await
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
    Ok(saved_form(leaving_for(&request, &settings)))
}
