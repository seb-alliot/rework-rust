//! `GET /tickets/blacklist` and `DELETE /tickets/blacklist/{user_id}`: who can
//! no longer open a ticket, and letting them again. Adding someone finds them
//! on Discord, which the bot still does.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::enter;
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::now, response::Failure, whole_row::whole_row},
    discord::{
        identities::once_each,
        present_members::{WrittenAccounts, written_accounts},
    },
    entities::ticket_blacklist::{Column, Entity, Model},
    guild::{access::InGuild, journal},
};

const JOURNAL: &str = "Tickets";
const MOST_ENTRIES: u64 = 500;
const PICTURE: u16 = 64;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

fn shown(entry: &Model, accounts: &WrittenAccounts) -> Value {
    let user_id = entry.user_id.as_str();
    let written = entry.username.as_deref().filter(|name| !name.is_empty());
    let mut shown = whole_row(entry);
    shown["username"] = json!(written.or(accounts.name(user_id)));
    shown["avatarUrl"] = json!(accounts.picture(user_id));
    shown
}

/// `GET /tickets/blacklist`, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;

    // Those that ran out are removed by reading: only what still holds shows.
    Entity::delete_many()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::ExpiresAt.lte(now()))
        .exec(db)
        .await?;
    let entries = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_ENTRIES)
        .all(db)
        .await?;
    let user_ids = once_each(entries.iter().map(|entry| entry.user_id.as_str()));
    let accounts = written_accounts(db, &data_id, &user_ids, PICTURE).await?;

    let entries: Vec<Value> = entries
        .iter()
        .map(|entry| shown(entry, &accounts))
        .collect();
    Ok(Json(json!({ "entries": entries })).into_response())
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
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}
