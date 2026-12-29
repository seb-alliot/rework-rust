//! `/api/dashboard/guilds/{guild_id}/calls`: the calls the staff planned, as they are
//! read.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use base_web::response::Failure;
use entities_team::{staff_call as call, staff_call_invitee as invitee, staff_member};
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
pub(super) struct CallInFull<'a> {
    #[serde(flatten)]
    call: Call<'a>,
    creator: Option<StaffMember<'a>>,
    invitees: Vec<InvitedMember<'a>>,
}

impl<'a> CallInFull<'a> {
    pub(super) fn of(
        call: &'a call::Model,
        invited: impl IntoIterator<Item = &'a invitee::Model>,
        staff: &'a HashMap<String, staff_member::Model>,
    ) -> Self {
        let known = |id: &str| staff.get(id).map(StaffMember::from);
        Self {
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
    }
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
    let calls = search!(call::Entity => GuildId eq data_id, desc ScheduledAt)
        .all(db)
        .await?;
    if calls.is_empty() {
        return Ok(Json(json!({ "calls": [] })).into_response());
    }
    let call_ids: Vec<&str> = calls.iter().map(|call| call.id.as_str()).collect();
    let invitees = search!(invitee::Entity => CallId in (call_ids))
        .all(db)
        .await?;
    let people = calls.iter().map(|call| call.creator_id.as_str()).chain(
        invitees
            .iter()
            .map(|invitee| invitee.staff_user_id.as_str()),
    );
    let staff = staff_by_id(db, people).await?;

    let mut invitees = by_owner(&invitees, |invitee| &invitee.call_id);
    let calls = calls
        .iter()
        .map(|call| {
            let invited = invitees.remove(call.id.as_str()).unwrap_or_default();
            CallInFull::of(call, invited, &staff)
        })
        .collect();
    Ok(Json(CallsAnswer { calls }).into_response())
}
