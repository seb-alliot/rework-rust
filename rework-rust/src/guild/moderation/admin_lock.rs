//! `/api/dashboard/guilds/{guild_id}/admin-lock`: the requests to give a role
//! or a member administrator permissions, which the lock holds until someone
//! trusted decides.
//!
//! Deciding stays with the bot: it asks Discord who owns the server, and
//! applies the permissions there.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base::common::{web::response::Failure, writing::format::iso_date};
use entities_kotbo_admin::admin_permission_request::{
    AdminPermissionRequestStatus as Status, Column, Entity, Model,
};
use guild_core::access::InGuild;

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

#[derive(Serialize)]
pub struct RequestsAnswer<'a> {
    pub requests: Vec<ShownRequest<'a>>,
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
    let requests: Vec<_> = requests.iter().map(request_as_json).collect();
    Ok(Json(RequestsAnswer { requests }).into_response())
}

#[derive(Serialize)]
pub struct RequestAnswer<'a> {
    pub request: ShownRequest<'a>,
}

/// `GET /admin-lock/{request_id}`
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(RequestInPath { request_id }): Path<RequestInPath>,
) -> Result<Response, Failure> {
    enter(&member)?;
    let request = find_request(&engine.db, &member.guild_id, &request_id).await?;
    let Some(request) = request else {
        let why = t("api.admin_lock_request_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Ok(Json(RequestAnswer {
        request: request_as_json(&request),
    })
    .into_response())
}

fn of_server(guild_id: &str) -> Select<Entity> {
    Entity::find().filter(Column::GuildId.eq(guild_id))
}

async fn find_request(db: &ADb, guild_id: &str, request_id: &str) -> Result<Option<Model>, DbErr> {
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRequest<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub status: &'a str,
    pub target_role_id: Option<&'a str>,
    pub target_role_name: Option<&'a str>,
    pub target_member_id: Option<&'a str>,
    pub requested_permission_bits: &'a str,
    pub pending_role_create_payload: Option<&'a Value>,
    pub requested_by_user_id: &'a str,
    pub requested_by_tag: Option<&'a str>,
    pub requested_via: &'a str,
    pub request_reason: Option<&'a str>,
    pub staff_channel_id: Option<&'a str>,
    pub staff_message_id: Option<&'a str>,
    pub decided_by_user_id: Option<&'a str>,
    pub decided_by_tag: Option<&'a str>,
    pub decision_reason: Option<&'a str>,
    pub decided_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn request_as_json(request: &Model) -> ShownRequest<'_> {
    ShownRequest {
        id: &request.id,
        guild_id: &request.guild_id,
        kind: request.kind.db_value(),
        status: request.status.db_value(),
        target_role_id: request.target_role_id.as_deref(),
        target_role_name: request.target_role_name.as_deref(),
        target_member_id: request.target_member_id.as_deref(),
        requested_permission_bits: &request.requested_permission_bits,
        pending_role_create_payload: request.pending_role_create_payload.as_ref(),
        requested_by_user_id: &request.requested_by_user_id,
        requested_by_tag: request.requested_by_tag.as_deref(),
        requested_via: &request.requested_via,
        request_reason: request.request_reason.as_deref(),
        staff_channel_id: request.staff_channel_id.as_deref(),
        staff_message_id: request.staff_message_id.as_deref(),
        decided_by_user_id: request.decided_by_user_id.as_deref(),
        decided_by_tag: request.decided_by_tag.as_deref(),
        decision_reason: request.decision_reason.as_deref(),
        decided_at: request.decided_at.as_ref().map(iso_date),
        created_at: iso_date(&request.created_at),
        updated_at: iso_date(&request.updated_at),
    }
}
