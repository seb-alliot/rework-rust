//! `DELETE /tickets/blacklist/{user_id}`: letting a member open tickets
//! again. Listing and adding read the members on Discord, which the bot
//! still does.
use runique::{prelude::*, translation::t};
use serde_json::json;

use super::enter;
use crate::{
    common::response::Failure,
    entities::ticket_blacklist::{Column, Entity},
    guild::{access::InGuild, journal},
};

const JOURNAL: &str = "Tickets";

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// `DELETE /tickets/blacklist/{user_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;

    let removed = Entity::delete_many()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id.as_str()))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.ticket_blacklist_entry_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }

    let details = format!("{user_id} peut de nouveau ouvrir un ticket.");
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Retrait blacklist tickets",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "success": true })).into_response())
}
