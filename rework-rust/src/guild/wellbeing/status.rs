//! `GET /wellbeing/status`: whether the server has a cell, and what the member
//! may do there. The page opens on it.
use crate::setup::customization::Labeled;
use chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::prelude::*;

use super::Cell;
use crate::setup::customization::{Customization, board_columns};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use guild_core::access::InGuild;

/// The owner confirms who is in the cell every so many days.
const REVIEW_DAYS: i64 = 30;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusAnswer<'a> {
    pub enabled: bool,
    pub require_reason: bool,
    pub break_glass_approval: bool,
    pub report_enabled: bool,
    pub is_team_member: bool,
    pub is_director: bool,
    pub can_configure: bool,
    pub has_case_access: bool,
    pub can_write_cases: bool,
    pub break_glass_expires_at: Option<String>,
    pub break_glass_log_id: Option<&'a String>,
    pub access_review_due: bool,
    pub dissolution_at: Option<String>,
    pub dissolution_by_name: Option<&'a String>,
    pub board_columns: Vec<Labeled>,
    pub customization: Option<Customization>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter(&engine.db, member).await?;
    let config = cell.config.as_ref();
    let reads_cases = cell.reads_cases();
    let is_review_due = cell.is_owner
        && config.is_some_and(|config| {
            let reviewed_at = config.access_reviewed_at.unwrap_or(config.created_at);
            config.enabled && now() - reviewed_at >= TimeDelta::days(REVIEW_DAYS)
        });
    let columns = if reads_cases {
        board_columns(config)
    } else {
        Vec::new()
    };
    Ok(Json(StatusAnswer {
        enabled: cell.is_enabled(),
        require_reason: config.is_none_or(|config| config.require_reason),
        break_glass_approval: config.is_some_and(|config| config.break_glass_approval),
        report_enabled: config.is_some_and(|config| config.report_enabled),
        is_team_member: cell.is_in_team,
        is_director: cell.is_director,
        can_configure: cell.is_owner,
        has_case_access: reads_cases,
        can_write_cases: cell.is_in_team,
        break_glass_expires_at: cell
            .emergency
            .as_ref()
            .map(|access| iso_date(&access.expires_at)),
        break_glass_log_id: cell.emergency.as_ref().map(|access| &access.id),
        access_review_due: is_review_due,
        dissolution_at: config
            .and_then(|config| config.dissolution_at.as_ref())
            .map(iso_date),
        dissolution_by_name: config.and_then(|config| config.dissolution_by_name.as_ref()),
        board_columns: columns,
        customization: reads_cases.then(|| Customization::of(config)),
    })
    .into_response())
}
