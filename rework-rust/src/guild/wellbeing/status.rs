//! `GET /wellbeing/status`: whether the server has a cell, and what the member
//! may do there. The page opens on it.
use chrono::TimeDelta;
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Cell,
    customization::{Customization, board_columns},
};
use crate::{
    common::{db::now, format::iso_date, response::Failure},
    guild::access::InGuild,
};

/// The owner confirms who is in the cell every so many days.
const REVIEW_DAYS: i64 = 30;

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
    Ok(Json(json!({
        "enabled": cell.is_enabled(),
        "requireReason": config.is_none_or(|config| config.require_reason),
        "breakGlassApproval": config.is_some_and(|config| config.break_glass_approval),
        "reportEnabled": config.is_some_and(|config| config.report_enabled),
        "isTeamMember": cell.is_in_team,
        "isDirector": cell.is_director,
        "canConfigure": cell.is_owner,
        "hasCaseAccess": reads_cases,
        "canWriteCases": cell.is_in_team,
        "breakGlassExpiresAt": cell.emergency.as_ref().map(|access| iso_date(&access.expires_at)),
        "breakGlassLogId": cell.emergency.as_ref().map(|access| &access.id),
        "accessReviewDue": is_review_due,
        // Turning the cell off waits a day: the team sees it, the owner may
        // change their mind.
        "dissolutionAt": config.and_then(|config| config.dissolution_at.as_ref()).map(iso_date),
        "dissolutionByName": config.and_then(|config| config.dissolution_by_name.as_ref()),
        "boardColumns": columns,
        "customization": reads_cases.then(|| Customization::of(config)),
    }))
    .into_response())
}
