//! `/raid-protection/reports`: the members reported by others, and what the
//! staff made of each report.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Doing, MOST_LISTED, enter};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::now, format::iso_date, request::non_empty, response::Failure},
    entities::member_report::{ActiveModel, Column, Entity, Model},
    guild::{
        access::{InGuild, Own},
        network::data_server,
    },
};

const PENDING: &str = "PENDING";

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    status: Option<String>,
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

/// Refuses a member who may not decide the reports.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// Closes the report `id`, acted on or set aside. A report is decided once. After
/// `check_write`.
pub async fn decide(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    is_resolved: bool,
) -> Result<(), Failure> {
    let db = &engine.db;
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

    let status = if is_resolved { "RESOLVED" } else { "DISMISSED" };
    let mut report: ActiveModel = report.into();
    report.status = Set(status.to_string());
    report.handled_by_id = Set(Some(member.session.user_id.clone()));
    report.handled_at = Set(Some(now()));
    report.update(db).await?;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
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
