//! The applications, the absences and the tasks of the staff.
use runique::{
    chrono_tz::Tz,
    prelude::{
        serde_json::{Value, json},
        tracing,
    },
};

use super::happened::Happened;
use crate::reading;
use base_writing::sent_values::date_in;
use guild_workflows::graph::catalog::Family;

pub async fn hired(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "staff": it.member("staffId").await,
        "grade": it.text("grade"),
    }))
}

pub async fn turned_down(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "staff": it.member("staffId").await,
        "reason": it.text("reason"),
    }))
}

pub async fn absence(it: &Happened<'_>) -> Option<Value> {
    let member = it.member("userId").await?;
    let server = reading::server_info(it.around).await;
    let server = server.inspect_err(|error| {
        let here = it.around.here;
        tracing::error!(%error, here, "fuseau du serveur illisible, absence sans automatisation");
    });
    let zone = server.ok()?.zone;
    Some(json!({
        "member": member,
        "absenceType": it.text("absenceType"),
        "reason": it.text("reason"),
        "startDate": day(&it.payload["startDate"], zone),
        "endDate": day(&it.payload["endDate"], zone),
    }))
}

/// The day `moment` falls on for the server, empty when it isn't said.
fn day(moment: &Value, zone: Tz) -> String {
    let written = moment.as_str().unwrap_or_default();
    if written.is_empty() {
        return String::new();
    }
    match date_in(written) {
        Some(date) => {
            let there = date.and_utc().with_timezone(&zone);
            there.format("%d/%m/%Y").to_string()
        }
        // As JavaScript writes it.
        None => "Invalid Date".to_string(),
    }
}

pub async fn absence_over(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "absenceType": it.text("absenceType"),
        "reason": it.text("reason"),
    }))
}

pub async fn task_done(it: &Happened<'_>) -> Value {
    json!({
        "member": it.member("userId").await,
        "title": it.text("title"),
        "priority": it.label(Family::TaskPriority, "priority"),
    })
}
