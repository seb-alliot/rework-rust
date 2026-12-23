//! `/api/dashboard/guilds/{guild_id}/admin-lock`: the requests to give a role
//! or a member administrator permissions, which the lock holds until someone
//! trusted decides.
//!
//! Deciding stays with the bot: it asks Discord who owns the server, and
//! applies the permissions there.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::guild::access::InGuild;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::admin_permission_request::{
        AdminPermissionRequestStatus as Status, Column, Entity, Model,
    },
};

const MOST_REQUESTS: u64 = 200;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    status: String,
}

#[derive(Deserialize)]
pub struct RequestInPath {
    request_id: String,
}

/// The requests are read by those who moderate.
fn enter(member: &InGuild) -> Result<(), Failure> {
    if member.access.can_moderate() {
        Ok(())
    } else {
        let why = t("api.admin_lock_moderators_only");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

/// `GET /admin-lock?status=`: the latest requests first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    enter(&member)?;
    let status = match asked.status.as_str() {
        "" => None,
        sent => Some(status_named(sent).ok_or_else(|| {
            Failure::refused(StatusCode::BAD_REQUEST, &t("api.admin_lock_status_invalid"))
        })?),
    };
    // Each server of a network keeps its own requests.
    let mut requests = of_server(&member.guild_id);
    if let Some(status) = status {
        requests = requests.filter(Column::Status.eq(status));
    }
    let requests = requests
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_REQUESTS)
        .all(&engine.db)
        .await?;
    let requests: Vec<Value> = requests.iter().map(shown).collect();
    Ok(Json(json!({ "requests": requests })).into_response())
}

/// `GET /admin-lock/{request_id}`
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(RequestInPath { request_id }): Path<RequestInPath>,
) -> Result<Response, Failure> {
    enter(&member)?;
    let request = one(&engine.db, &member.guild_id, &request_id).await?;
    let Some(request) = request else {
        let why = t("api.admin_lock_request_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Ok(Json(json!({ "request": shown(&request) })).into_response())
}

fn of_server(guild_id: &str) -> Select<Entity> {
    Entity::find().filter(Column::GuildId.eq(guild_id))
}

async fn one(db: &ADb, guild_id: &str, request_id: &str) -> Result<Option<Model>, DbErr> {
    of_server(guild_id)
        .filter(Column::Id.eq(request_id))
        .one(db)
        .await
}

fn status_named(sent: &str) -> Option<Status> {
    use Status::{Approved, Expired, Pending, Rejected};
    [Pending, Approved, Rejected, Expired]
        .into_iter()
        .find(|status| status.db_value() == sent)
}

fn shown(request: &Model) -> Value {
    json!({
        "id": request.id,
        "guildId": request.guild_id,
        "type": request.kind.db_value(),
        "status": request.status.db_value(),
        "targetRoleId": request.target_role_id,
        "targetRoleName": request.target_role_name,
        "targetMemberId": request.target_member_id,
        "requestedPermissionBits": request.requested_permission_bits,
        "pendingRoleCreatePayload": request.pending_role_create_payload,
        "requestedByUserId": request.requested_by_user_id,
        "requestedByTag": request.requested_by_tag,
        "requestedVia": request.requested_via,
        "requestReason": request.request_reason,
        "staffChannelId": request.staff_channel_id,
        "staffMessageId": request.staff_message_id,
        "decidedByUserId": request.decided_by_user_id,
        "decidedByTag": request.decided_by_tag,
        "decisionReason": request.decision_reason,
        "decidedAt": request.decided_at.as_ref().map(iso_date),
        "createdAt": iso_date(&request.created_at),
        "updatedAt": iso_date(&request.updated_at),
    })
}
