//! `/api/dashboard/guilds/{guild_id}/calls`: the calls the staff planned.
//!
//! Planning, changing and canceling a call stay with the bot: it opens the
//! voice channel and invites on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    common::response::Failure,
    entities::{staff_call as call, staff_call_invitee as invitee},
    guild::{
        absences::{rows, staff_by_id},
        access::InGuild,
        network::data_server,
    },
};

/// `GET /calls`: the calls of the staff, the latest first, with who planned
/// each and who is invited.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let calls = call::Entity::find()
        .filter(call::Column::GuildId.eq(data_id))
        .order_by_desc(call::Column::ScheduledAt)
        .all(db)
        .await?;
    if calls.is_empty() {
        return Ok(Json(json!({ "calls": [] })).into_response());
    }
    let invitees = invitee::Entity::find()
        .filter(invitee::Column::CallId.is_in(calls.iter().map(|call| call.id.as_str())))
        .all(db)
        .await?;
    let people = calls.iter().map(|call| call.creator_id.as_str()).chain(
        invitees
            .iter()
            .map(|invitee| invitee.staff_user_id.as_str()),
    );
    let staff = staff_by_id(db, people).await?;

    let calls: Vec<Value> = calls
        .iter()
        .map(|call| {
            let invitees: Vec<Value> = invitees
                .iter()
                .filter(|invitee| invitee.call_id == call.id)
                .map(|invitee| {
                    let mut shown = rows::invitee(invitee);
                    shown["staffMember"] = staff
                        .get(&invitee.staff_user_id)
                        .map(rows::staff_member)
                        .into();
                    shown
                })
                .collect();
            let mut shown = rows::call(call);
            shown["creator"] = staff.get(&call.creator_id).map(rows::staff_member).into();
            shown["invitees"] = invitees.into();
            shown
        })
        .collect();
    Ok(Json(json!({ "calls": calls })).into_response())
}
