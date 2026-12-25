//! `/raid-protection/reports`: the members reported by others, and what the
//! staff made of each report.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Doing, MOST_LISTED, enter};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::now,
        web::{request::non_empty, response::Failure},
        writing::format::iso_date,
    },
};
use entities_protection::member_report::{ActiveModel, Column, Entity, Model};
use guild_core::{
    access::{InGuild, Own},
    network::data_server,
};

const PENDING: &str = "PENDING";

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    status: Option<String>,
}

#[derive(Serialize)]
pub struct ReportsAnswer<'a> {
    pub reports: Vec<ShownReport<'a>>,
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

    let reports: Vec<_> = reports.iter().map(report_as_json).collect();
    Ok(Json(ReportsAnswer { reports }).into_response())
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownReport<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub reporter_id: &'a str,
    pub target_id: &'a str,
    pub reason: &'a str,
    pub channel_id: Option<&'a str>,
    pub message_id: Option<&'a str>,
    pub message_content: Option<&'a str>,
    pub status: &'a str,
    pub handled_by_id: Option<&'a str>,
    pub handled_at: Option<String>,
    pub created_at: String,
}

fn report_as_json(report: &Model) -> ShownReport<'_> {
    ShownReport {
        id: &report.id,
        guild_id: &report.guild_id,
        reporter_id: &report.reporter_id,
        target_id: &report.target_id,
        reason: &report.reason,
        channel_id: report.channel_id.as_deref(),
        message_id: report.message_id.as_deref(),
        message_content: report.message_content.as_deref(),
        status: &report.status,
        handled_by_id: report.handled_by_id.as_deref(),
        handled_at: report.handled_at.as_ref().map(iso_date),
        created_at: iso_date(&report.created_at),
    }
}
