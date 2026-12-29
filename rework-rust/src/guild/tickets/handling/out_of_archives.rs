//! `POST /tickets/{ticket_id}/unarchive`: an archived ticket comes back among
//! the closed ones, its channel open to the staff again.
use runique::{prelude::*, translation::t};

use super::one_ticket::{Actor, TicketInPath, changed_ticket, find_ticket};
use crate::{
    cycle::archiving,
    enter_to_write,
    records::journal::{self, Event},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use guild_core::access::Own;

/// How the member is named when their session has no name.
const UNNAMED: &str = "Staff";

/// `POST /tickets/{ticket_id}/unarchive`. For who may set tickets up.
pub async fn unarchive(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter_to_write(db, &member).await?;
    let ticket = find_ticket(db, &data_id, ticket_id).await?;
    let session = &member.session;
    let actor = Actor::signed_in(&session.user_id, &session.username, UNNAMED);
    let unarchived = archiving::unarchive(&engine, ticket, &actor).await;
    let ticket = unarchived.map_err(|why| {
        // The bot hides why: its own reasons aren't written for the member.
        tracing::warn!(%why, "ticket non désarchivé");
        Failure::refused(StatusCode::BAD_REQUEST, &t("api.unexpected_error"))
    })?;
    let guild_id = &member.guild_id;
    forget_server_at_once(&engine, guild_id).await;
    journal::tell_ticket_event(&engine, guild_id, &ticket, &actor, Event::Unarchived).await;
    Ok(changed_ticket(&ticket))
}
