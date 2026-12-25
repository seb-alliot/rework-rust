//! `/api/dashboard/guilds/{guild_id}/meetings`: the meetings of the staff.
//!
//! Planning, changing and canceling a meeting stay with the bot: it keeps
//! the Discord event and the announcement in step.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use base::common::web::response::Failure;
use entities_team::{staff_meeting as meeting, staff_meeting_presence as presence, staff_member};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
    staff_rows as rows,
    staff_rows::staff_by_id,
};

/// The module, and its section.
const MEETINGS: &str = "meetings";

#[derive(Serialize)]
pub struct MeetingsAnswer {
    pub meetings: Vec<Value>,
}

/// `GET /meetings`: the meetings of the staff, the latest first, with who
/// answered each.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, MEETINGS).await?.rights(MEETINGS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(MEETINGS));
    }
    let data_id = data_server(db, &member.guild_id).await;
    let meetings = meeting::Entity::find()
        .filter(meeting::Column::GuildId.eq(data_id))
        .order_by_desc(meeting::Column::ScheduledAt)
        .all(db)
        .await?;
    if meetings.is_empty() {
        return Ok(Json(json!({ "meetings": [] })).into_response());
    }
    let presences = presence::Entity::find()
        .filter(
            presence::Column::MeetingId.is_in(meetings.iter().map(|meeting| meeting.id.as_str())),
        )
        .all(db)
        .await?;
    let staff = staff_by_id(
        db,
        presences
            .iter()
            .map(|presence| presence.staff_user_id.as_str()),
    )
    .await?;

    let meetings: Vec<Value> = meetings
        .iter()
        .map(|meeting| {
            let presences: Vec<Value> = presences
                .iter()
                .filter(|presence| presence.meeting_id == meeting.id)
                .map(|presence| {
                    let mut shown = rows::presence(presence);
                    shown["staffMember"] = staff
                        .get(&presence.staff_user_id)
                        .map(member_summary)
                        .into();
                    shown
                })
                .collect();
            let mut shown = rows::meeting(meeting);
            shown["presences"] = presences.into();
            shown
        })
        .collect();
    Ok(Json(MeetingsAnswer { meetings }).into_response())
}

/// What a meeting tells of each member who answered.
fn member_summary(member: &staff_member::Model) -> Value {
    json!({
        "username": member.username,
        "displayName": member.display_name,
        "avatarUrl": member.avatar_url,
        "userId": member.user_id,
    })
}
