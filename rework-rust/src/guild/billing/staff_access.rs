//! `PATCH /api/dashboard/guilds/{guild_id}/billing/staff-access`: `{ enabled }`, whether
//! the staff of the server reads its billing.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::billing_member::Manager;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_web::{request::JsonBody, response::Failure};
use entities_servers::guild;

pub async fn save(
    Extension(engine): Extension<AEngine>,
    Manager(member): Manager,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let Some(is_open) = body["enabled"].as_bool() else {
        let why = t("api.request_body_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let row = guild::ActiveModel {
        id: Set(member.guild_id.clone()),
        billing_staff_access: Set(is_open),
        ..Default::default()
    };
    create_or_change(&engine.db, row, &[guild::Column::Id]).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    let guild_id = member.guild_id;
    tracing::info!(guild_id, is_open, "facturation ouverte ou fermée au staff");
    Ok(Json(json!({ "staffAccess": is_open })).into_response())
}
