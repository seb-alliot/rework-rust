//! `/api/dashboard/guilds/{guild_id}/calls`: the calls the staff planned.
//!
//! Planning, changing and canceling a call stay with the bot: it opens the
//! voice channel and invites on Discord.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use base_web::response::Failure;
use entities_team::{staff_call as call, staff_call_invitee as invitee};
use guild_core::{
    access::InGuild,
    network::data_server,
    staff_rows::{Call, Invitee, StaffMember, staff_by_id},
};
use guild_tutoring::by_owner;

#[derive(Serialize)]
struct CallsAnswer<'a> {
    calls: Vec<CallInFull<'a>>,
}

#[derive(Serialize)]
struct CallInFull<'a> {
    #[serde(flatten)]
    call: Call<'a>,
    creator: Option<StaffMember<'a>>,
    invitees: Vec<InvitedMember<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InvitedMember<'a> {
    #[serde(flatten)]
    invitee: Invitee<'a>,
    staff_member: Option<StaffMember<'a>>,
}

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

    let known = |id: &str| staff.get(id).map(StaffMember::from);
    let mut invitees = by_owner(&invitees, |invitee| &invitee.call_id);
    let calls = calls
        .iter()
        .map(|call| {
            let invited = invitees.remove(call.id.as_str()).unwrap_or_default();
            CallInFull {
                call: call.into(),
                creator: known(&call.creator_id),
                invitees: invited
                    .into_iter()
                    .map(|invitee| InvitedMember {
                        invitee: invitee.into(),
                        staff_member: known(&invitee.staff_user_id),
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(Json(CallsAnswer { calls }).into_response())
}
