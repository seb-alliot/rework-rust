//! `POST /tickets/{ticket_id}/rename`: another name for the ticket's channel.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::one_ticket::{Actor, TicketInPath, find_ticket};
use crate::{cycle::renaming, enter_to_write};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::read_column;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_servers::guild;
use guild_core::access::Own;

/// How the member is named when their session has no name.
const UNNAMED: &str = "Utilisateur";

/// `POST /tickets/{ticket_id}/rename`, with a `name`. For who may set
/// tickets up.
/// Nothing changes in the database: the name is the channel's.
pub async fn rename(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter_to_write(db, &member).await?;
    let ticket = find_ticket(db, &data_id, ticket_id).await?;
    let asked = sent["name"].as_str().map_or("", str::trim);
    if asked.is_empty() {
        let why = t("api.ticket_name_required");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let known = read_column::<guild::Entity, String>(
        db,
        guild::Column::Id,
        (guild::Column::Id, &member.guild_id),
    )
    .await?;
    if known.is_none() {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }

    let session = &member.session;
    let actor = Actor::signed_in(&session.user_id, &session.username, UNNAMED);
    let renamed = renaming::rename(&engine, &ticket, &actor, asked).await;
    let name = renamed.map_err(|why| {
        tracing::error!(%why, "salon du ticket non renommé");
        rename_failure()
    })?;
    let name = name.ok_or_else(rename_failure)?;
    forget_server_at_once(&engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::TICKETS);
    Ok(Json(json!({ "success": true, "channelName": name })).into_response())
}

fn rename_failure() -> Failure {
    let why = t("api.ticket_rename_failed");
    Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
}
