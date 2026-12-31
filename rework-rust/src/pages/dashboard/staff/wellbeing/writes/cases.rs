//! The cases of the cell: opened, changed, thrown away. What they hold is in `case_items`.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Told, here, refusal_with_text, told};
use crate::show_bin;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_form_and_values},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::access::Own;
use guild_wellbeing::{
    self as wellbeing,
    formulaires::{CaseChange, CaseOpening, NetworkReferent},
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, refused, with_failure_message},
    writing::translated_texts::text,
};

/// `POST /wellbeing/cases/new`.
pub async fn open_new_case(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let done = async {
        let (_, body) = sent_form_and_values::<CaseOpening>(&request).await?;
        let is_from_signal = body.contains_key("signalId");
        let answer = answer_of_write(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::cases::new_case::open(engine, member, JsonBody(Value::Object(body))).await
        })
        .await?;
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
        let answer = answer_of_write(async {
            let case = path_with("case_id", &named(&request, "case_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::cases::follow_up::case_changes::change(
                engine,
                member,
                case,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await?;
        Ok(Told::case_changed(answer, Some("toast_wb_case_updated")))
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
        let answer = answer_of_write(async {
            let case = path_with("case_id", &named(&request, "case_id"))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::cases::network::network_changes::entrust(
                engine,
                member,
                case,
                JsonBody(Value::Object(body)),
            )
            .await
        })
        .await?;
        Ok(Told::case_changed(answer, Some(said)))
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
    let done = match deed.as_str() {
        "extend" => {
            let done = extend_case(&visit, &id).await;
            return Ok(told(&visit, &request, done).await);
        }
        "purge-request" | "purge" => return purge(&engine, &visit, request, &deed).await,
        "resources" => {
            let sent = answer_of_write(async {
                let case = path_with("case_id", &id)?;
                let (engine, member) = (visit.engine(), Own(visit.member.clone()));
                wellbeing::cases::follow_up::help_sent::send(engine, member, case).await
            })
            .await;
            sent.map(|answer| Told::case_changed(answer, Some("toast_wb_resources_sent")))
        }
        "restore" => {
            let restored = answer_of_write(async {
                let case = path_with("case_id", &id)?;
                let (engine, member) = (visit.engine(), Own(visit.member.clone()));
                wellbeing::cases::removal::case_bin::restore(engine, member, case).await
            })
            .await;
            restored.map(|_| Told {
                said: Some(text("toast_wb_case_restored")),
                event: "wb:case-added",
                detail: json!({ "id": id }),
            })
        }
        "delete" => {
            let thrown = answer_of_write(async {
                let case = path_with("case_id", &id)?;
                let (engine, member) = (visit.engine(), Own(visit.member.clone()));
                wellbeing::cases::removal::case_bin::throw_away(engine, member, case).await
            })
            .await;
            thrown
                .map(|_| Told {
                    said: Some(text("toast_wb_case_trashed")),
                    event: "wb:case-removed",
                    detail: json!({ "id": id }),
                })
                .map_err(|failure| refusal_with_text(failure, "toast_wb_delete_failed"))
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    Ok(told(&visit, &request, done).await)
}

async fn extend_case(visit: &Visit, id: &str) -> Result<Told, Failure> {
    let sent = answer_of_write(async {
        let case = path_with("case_id", id)?;
        let (engine, member) = (visit.engine(), Own(visit.member.clone()));
        wellbeing::cases::follow_up::case_follow_up::extend(engine, member, case).await
    });
    let answer = sent.await?;
    Ok(Told::case_changed(answer, Some("toast_wb_case_extended")))
}

/// Asks to erase a case of the bin before its time, or approves it: the bin again.
async fn purge(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    deed: &str,
) -> Result<Response, Failure> {
    let done = answer_of_write(async {
        let case = path_with("case_id", &named(&request, "case_id"))?;
        let (engine, member) = (visit.engine(), Own(visit.member.clone()));
        if deed == "purge" {
            wellbeing::cases::removal::erasure::erase(engine, member, case).await
        } else {
            wellbeing::cases::removal::erasure::ask(engine, member, case).await
        }
    });
    if let Err(failure) = done.await {
        return Ok(refused(&request, failure, &here(visit)).await);
    }
    let said = text(if deed == "purge" {
        "toast_wb_case_purged"
    } else {
        "toast_wb_purge_requested"
    });
    let bin = show_bin(engine, visit, request).await?;
    Ok(with_failure_message(bin, &said))
}
