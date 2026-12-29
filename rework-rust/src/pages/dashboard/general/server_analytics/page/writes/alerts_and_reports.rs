//! The alerts and the scheduled reports.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{NEW, Said, answer, named, own_address};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::written_by,
    visit::member_visit::{OwnVisit, Visit},
};
use guild_analytics::{
    formulaires::{AlertRule, ReportSchedule},
    kept::{alerts, report_schedules},
};
use tools::{answers::route_answers::path_with, forms::htmx_forms::check_action};

/// `POST /analytics/alerts/save/{id}`, `new` for one that isn't written yet.
pub async fn save_alert(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<AlertRule>(AlertRule::NAME);
    let id = Some(named(&request, "id")).filter(|id| *id != NEW);
    let written = alerts::save_sent(&engine, &visit.member, id, form, &request).await;
    let written = written.map(|_| Said::done("anx_alert_saved"));
    answer(&engine, &visit, request, written).await
}

async fn write_alert(visit: &Visit, id: &str, rule: Value) -> Result<Value, Failure> {
    let id = path_with("id", id)?;
    written_by(alerts::change(
        visit.engine(),
        own_address(visit),
        id,
        JsonBody(rule),
    ))
    .await
}

/// `POST /analytics/alerts/{id}/{deed}`
pub async fn act_on_alert(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "id");
    let deed = named(&request, "deed");
    if !["enable", "disable", "delete"].contains(&deed) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let written = match check_action(&request).await {
        Ok(()) if deed == "delete" => {
            let rule = path_with("id", id)?;
            written_by(alerts::remove(visit.engine(), own_address(&visit), rule)).await
        }
        Ok(()) => {
            let read = alerts::read(visit.engine(), visit.member.clone());
            let known = written_by(read).await;
            let is_on = deed == "enable";
            match known.and_then(|known| {
                switched(&known["rules"], id, is_on, "api.analytics_alert_not_found")
            }) {
                Ok(rule) => write_alert(&visit, id, rule).await,
                Err(failure) => Err(failure),
            }
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// The one of `known` whose id is `id`, on or off: its route takes the whole of it.
/// `missing`: what to say of one that is gone.
fn switched(known: &Value, id: &str, is_on: bool, missing: &str) -> Result<Value, Failure> {
    let known = known.as_array().map(Vec::as_slice).unwrap_or_default();
    let Some(one) = known.iter().find(|one| one["id"] == id) else {
        return Err(Failure::refused(StatusCode::NOT_FOUND, &t(missing)));
    };
    let mut one = one.clone();
    one["enabled"] = json!(is_on);
    Ok(one)
}

/// `POST /analytics/reports/save/{id}`, `new` for one that isn't written yet.
pub async fn save_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<ReportSchedule>(ReportSchedule::NAME);
    let id = Some(named(&request, "id")).filter(|id| *id != NEW);
    let written = report_schedules::save_sent(&engine, &visit.member, id, form, &request).await;
    let written = written.map(|_| Said::done("anx_rep_saved"));
    answer(&engine, &visit, request, written).await
}

async fn write_report(visit: &Visit, id: &str, schedule: Value) -> Result<Value, Failure> {
    let id = path_with("id", id)?;
    let sent = JsonBody(schedule);
    written_by(report_schedules::change(
        visit.engine(),
        own_address(visit),
        id,
        sent,
    ))
    .await
}

/// `POST /analytics/reports/{id}/{deed}`
pub async fn act_on_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "id");
    let deed = named(&request, "deed");
    if !["enable", "disable", "delete", "test"].contains(&deed) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let written = match check_action(&request).await {
        Ok(()) if deed == "test" => {
            let schedule = path_with("id", id)?;
            written_by(report_schedules::sent_report::send(
                visit.engine(),
                own_address(&visit),
                schedule,
            ))
            .await
        }
        Ok(()) if deed == "delete" => {
            let schedule = path_with("id", id)?;
            written_by(report_schedules::remove(
                visit.engine(),
                own_address(&visit),
                schedule,
            ))
            .await
        }
        Ok(()) => {
            let read = report_schedules::read(visit.engine(), visit.member.clone());
            let known = written_by(read).await;
            let is_on = deed == "enable";
            match known.and_then(|known| {
                switched(
                    &known["schedules"],
                    id,
                    is_on,
                    "api.analytics_report_not_found",
                )
            }) {
                Ok(schedule) => write_report(&visit, id, schedule).await,
                Err(failure) => Err(failure),
            }
        }
        Err(failure) => Err(failure),
    };
    let said = if deed == "test" {
        Said::done("anx_rep_test_sent")
    } else {
        Said::Nothing
    };
    answer(&engine, &visit, request, written.map(|_| said)).await
}
