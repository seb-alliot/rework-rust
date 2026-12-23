//! `/raid-protection/reports`: the members reported by others, and what the
//! staff made of each report.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{Doing, MOST_LISTED, enter};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::now,
        format::iso_date,
        request::{JsonBody, non_empty},
        response::Failure,
        sent_values::is_truthy,
    },
    entities::member_report::{ActiveModel, Column, Entity, Model},
    guild::{access::Own, network::data_server},
};

const PENDING: &str = "PENDING";

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    status: Option<String>,
}

#[derive(Deserialize)]
pub struct ReportInPath {
    id: String,
}

/// `GET /raid-protection/reports?status=`: the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let mut reports = Entity::find().filter(Column::GuildId.eq(data_id));
    if let Some(status) = asked.status {
        reports = reports.filter(Column::Status.eq(status));
    }
    let reports = reports
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_LISTED)
        .all(db)
        .await?;

    let reports: Vec<Value> = reports.iter().map(shown).collect();
    Ok(Json(json!({ "reports": reports })).into_response())
}

/// `POST /raid-protection/reports/{id}/decision`: `{ resolved }`, whether the
/// report was acted on or set aside. A report is decided once.
pub async fn decide(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ReportInPath { id }): Path<ReportInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let report = Entity::find_by_id(id)
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(PENDING))
        .one(db)
        .await?;
    let Some(report) = report else {
        let why = t("api.report_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let is_resolved = body.get("resolved").is_some_and(is_truthy);
    let status = if is_resolved { "RESOLVED" } else { "DISMISSED" };
    let mut report: ActiveModel = report.into();
    report.status = Set(status.to_string());
    report.handled_by_id = Set(Some(member.session.user_id.clone()));
    report.handled_at = Set(Some(now()));

    let report = report.update(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "report": shown(&report) })).into_response())
}

fn shown(report: &Model) -> Value {
    json!({
        "id": report.id,
        "guildId": report.guild_id,
        "reporterId": report.reporter_id,
        "targetId": report.target_id,
        "reason": report.reason,
        "channelId": report.channel_id,
        "messageId": report.message_id,
        "messageContent": report.message_content,
        "status": report.status,
        "handledById": report.handled_by_id,
        "handledAt": report.handled_at.as_ref().map(iso_date),
        "createdAt": iso_date(&report.created_at),
    })
}
