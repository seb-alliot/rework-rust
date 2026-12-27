//! `/raid-protection/reports`: the members reported by others, and what the
//! staff made of each report. The bot decides them: it closes the message of the
//! staff and tells who reported.
use runique::prelude::Serialize;
use runique::prelude::*;

use super::{Doing, MOST_LISTED, enter};
use base_web::{request::non_empty, response::Failure};
use base_writing::format::iso_date;
use entities_protection::member_report::{Column, Entity, Model};
use guild_core::{access::Own, network::data_server};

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
