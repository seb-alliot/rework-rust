//! `GET /api/dashboard/users/{user_id}/staff-stats?guildId=`: the figures of a member
//! of the staff.
use runique::prelude::*;

use super::{OnServer, PersonInPath};
use crate::{refused, team::member_sheet::ShownDay};
use base_auth::signed_in::SignedIn;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::{staff_activity as activity, staff_member, staff_warning as warning};
use guild_core::network::data_server_of;

const DAYS_COUNTED: u64 = 30;

pub async fn read_stats(
    Extension(engine): Extension<AEngine>,
    signed_in: SignedIn,
    Path(PersonInPath { user_id }): Path<PersonInPath>,
    Query(asked): Query<OnServer>,
) -> Result<Response, Failure> {
    let reader = asked.reader(&engine, signed_in).await?;
    let db = &engine.db;
    let data_id = data_server_of(db, &reader.guild_id, staff_member::Entity).await;
    let line = search!(staff_member::Entity => GuildId eq data_id.as_str(), UserId eq user_id)
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.staff_member_not_found"))?;
    let (active_warnings, days) = tokio::try_join!(
        search!(warning::Entity => StaffUserId eq line.id.as_str(), IsActive eq true).count(db),
        search!(activity::Entity => StaffUserId eq line.id.as_str(), desc ActivityDate)
            .limit(DAYS_COUNTED)
            .all(db),
    )?;
    let (total_messages, total_voice_minutes) = totals(&days);
    let stats = StaffStats {
        total_messages,
        total_voice_minutes,
        active_warnings,
        joined_staff_at: IsoDate(line.joined_staff_at),
        current_role_started_at: IsoDate(line.current_role_started_at),
        activities: days.iter().map(ShownDay::from).collect(),
    };
    Ok(Json(StatsAnswer { stats }).into_response())
}

#[derive(Serialize)]
struct StatsAnswer<'a> {
    stats: StaffStats<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StaffStats<'a> {
    total_messages: i64,
    total_voice_minutes: i64,
    active_warnings: u64,
    joined_staff_at: IsoDate,
    current_role_started_at: IsoDate,
    activities: Vec<ShownDay<'a>>,
}

/// The messages and the minutes in voice channels of these days.
pub(super) fn totals(days: &[activity::Model]) -> (i64, i64) {
    let messages = days.iter().map(|day| i64::from(day.message_count)).sum();
    let minutes = days.iter().map(|day| i64::from(day.voice_minutes)).sum();
    (messages, minutes)
}
