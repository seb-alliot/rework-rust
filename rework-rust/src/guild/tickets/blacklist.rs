//! `/tickets/blacklist`: who can no longer open a ticket, and letting them
//! again.
use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::enter;
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::{create_or_change, now},
        format::{is_discord_id, iso_date},
        request::JsonBody,
        response::Failure,
        sent_values::{cut, number, text},
        whole_row::whole_row,
    },
    discord::{
        identities::once_each,
        present_members::{WrittenAccounts, written_accounts},
        server::ask_user,
    },
    entities::ticket_blacklist::{ActiveModel, Column, Entity, Model},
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

/// `POST /tickets/blacklist`: `{ userId, reason?, durationDays?, allowReopen? }`.
/// Someone already in it takes the new reason and the new end.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    const LONGEST_DAYS: f64 = 3650.0;
    const DAY_MS: f64 = 86_400_000.0;

    let db = &engine.db;
    let data_id = enter(db, &member).await?;

    let user_id = text(sent.get("userId"));
    if !is_discord_id(user_id) {
        let why = t("api.discord_id_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let days = number(sent.get("durationDays")).filter(|days| *days > 0.0);
    let expires_at = days.map(|days| {
        let lasts = days.min(LONGEST_DAYS) * DAY_MS;
        now() + TimeDelta::milliseconds(lasts as i64)
    });
    let reason = cut(text(sent.get("reason")), 500);
    let allow_reopen = sent.get("allowReopen") == Some(&Value::Bool(true));
    // Someone Discord doesn't name is kept out under their identifier.
    let account = ask_user(user_id).await.ok().flatten();
    let username = account.map(|account| account.username);

    let session = &member.session;
    let entry = ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(user_id.to_string()),
        username: Set(username.clone()),
        reason: Set((!reason.is_empty()).then(|| reason.to_string())),
        expires_at: Set(expires_at),
        allow_reopen: Set(allow_reopen),
        added_by_user_id: Set(Some(session.user_id.clone())),
        added_by_tag: Set(Some(session.username.clone())),
        ..Default::default()
    };
    let entry = create_or_change(db, entry, &[Column::GuildId, Column::UserId]).await?;

    let name = username.as_deref().unwrap_or(user_id);
    let mut details = format!("{name} ne peut plus ouvrir de ticket");
    if let Some(until) = &expires_at {
        details.push_str(&format!(" jusqu'au {}", iso_date(until)));
    }
    details.push('.');
    if allow_reopen {
        details.push_str(" Réouverture de ses anciens tickets autorisée.");
    }
    if !reason.is_empty() {
        details.push_str(&format!(" Raison : {reason}"));
    }
    let line = journal::Entry {
        module: JOURNAL,
        action: "Blacklist tickets",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, line).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true, "entry": whole_row(&entry) })).into_response())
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
