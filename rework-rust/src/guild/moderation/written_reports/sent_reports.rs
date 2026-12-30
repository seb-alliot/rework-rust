//! The reports, as the dashboard's API sends them.
// Bot: modules/sanctions.ts, `_shared.ts`, `evidence.ts`.
use runique::{
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
    translation::t,
};

use super::{
    new_report::{Written, write},
    report_changes::{Changes, change, check},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{date, text};
use entities_sanctions::sanction_report::Entity;
use guild_core::{access::Own, network::data_server_of};

/// `POST /sanctions/reports`
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    check(&engine.db, &member).await?;
    let read = |name: &str| text(sent.get(name)).to_string();
    let written = Written {
        incident_at: sent.get("incidentAt").and_then(date),
        duration_label: read("sanctionDurationLabel"),
        broken_rules: cleaned_rules(&read("brokenRules")),
        detailed_reason: read("detailedReason"),
        evidence_links: web_links(&sent["evidenceLinks"]),
        additional_notes: Some(read("additionalNotes")).filter(|notes| !notes.is_empty()),
    };
    let id = write(&engine, &member, &read("sanctionId"), written).await?;
    let answer = Json(json!({ "ok": true, "reportId": id }));
    Ok((StatusCode::CREATED, answer).into_response())
}

/// `PATCH /sanctions/reports/{report_id}`: what isn't sent stays as it was.
pub async fn send_changes(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, report_id)): Path<(String, String)>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let report = search!(Entity => Id eq report_id.as_str(), GuildId eq data_id)
        .first(db)
        .await?;
    let report = report.ok_or_else(|| {
        let why = t("api.sanction_report_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })?;
    let read = |name: &str| sent.get(name).map(|value| text(Some(value)).to_string());
    let links = match sent.get("evidenceLinks") {
        Some(links) => web_links(links),
        None => web_links(&json!(report.evidence_links)),
    };
    let changes = Changes {
        broken_rules: read("brokenRules")
            .map_or(report.broken_rules, |rules| cleaned_rules(&rules)),
        detailed_reason: read("detailedReason").unwrap_or(report.detailed_reason),
        evidence_links: links,
        additional_notes: read("additionalNotes").map_or(report.additional_notes, |notes| {
            Some(notes).filter(|notes| !notes.is_empty())
        }),
    };
    change(&engine, &member, &report_id, changes).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// The addresses a browser may open, the others left out.
fn web_links(links: &Value) -> Vec<String> {
    let links = links.as_array().into_iter().flatten();
    links
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|link| {
            let link = link.to_lowercase();
            link.starts_with("http://") || link.starts_with("https://")
        })
        .map(str::to_string)
        .collect()
}

/// The articles as a report keeps them: those with a title and a description. A text
/// that isn't a list of articles is kept as it is.
fn cleaned_rules(rules: &str) -> String {
    let Ok(Value::Array(sent)) = serde_json::from_str::<Value>(rules) else {
        return rules.to_string();
    };
    let kept: Vec<Value> = sent.iter().filter_map(article).collect();
    if kept.is_empty() {
        rules.to_string()
    } else {
        Value::Array(kept).to_string()
    }
}

fn article(sent: &Value) -> Option<Value> {
    let read = |name: &str, other: &str| {
        let value = sent.get(name).filter(|value| value.is_string());
        let value = text(value.or_else(|| sent.get(other)));
        (!value.is_empty()).then_some(value)
    };
    let emoji = Some(text(sent.get("emoji"))).filter(|emoji| !emoji.is_empty());
    let place = sent.get("sortOrder").filter(|place| place.is_number());
    Some(json!({
        "id": read("id", "id")?,
        "title": read("title", "label")?,
        "description": read("description", "details")?,
        "emoji": emoji,
        "sortOrder": place.cloned().unwrap_or_else(|| json!(0)),
    }))
}
