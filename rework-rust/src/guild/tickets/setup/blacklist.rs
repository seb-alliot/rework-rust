//! `/tickets/blacklist`: who can no longer open a ticket, and letting them
//! again.
use runique::chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*, translation::t};

use crate::{enter, formulaires::BlacklistedMember};
use base_database::db::{create_or_change, now};
use base_discord::server_content::server::ask_user;
use base_discord_people::{
    identities::once_each,
    present_members::{WrittenAccounts, written_accounts},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{IsoDate, is_discord_id, iso_date},
    sent_values::{number, text},
};
use entities_support::ticket_blacklist::{ActiveModel, Column, Entity, Model};
use form_shared::sent_columns::checked;
use guild_core::{access::InGuild, journal, network::data_server};

const JOURNAL: &str = "Tickets";
const MOST_ENTRIES: u64 = 500;
const PICTURE: u16 = 64;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// Who is kept out, as the bot writes the row.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEntry<'a> {
    id: &'a str,
    guild_id: &'a str,
    user_id: &'a str,
    username: Option<&'a str>,
    reason: Option<&'a str>,
    added_by_user_id: Option<&'a str>,
    added_by_tag: Option<&'a str>,
    allow_reopen: bool,
    expires_at: Option<IsoDate>,
    created_at: IsoDate,
}

impl<'a> From<&'a Model> for ShownEntry<'a> {
    fn from(entry: &'a Model) -> Self {
        Self {
            id: &entry.id,
            guild_id: &entry.guild_id,
            user_id: &entry.user_id,
            username: entry.username.as_deref(),
            reason: entry.reason.as_deref(),
            added_by_user_id: entry.added_by_user_id.as_deref(),
            added_by_tag: entry.added_by_tag.as_deref(),
            allow_reopen: entry.allow_reopen,
            expires_at: entry.expires_at.map(IsoDate),
            created_at: IsoDate(entry.created_at),
        }
    }
}

/// The same with their picture, and their name of today when none was written.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedEntry<'a> {
    #[serde(flatten)]
    entry: ShownEntry<'a>,
    avatar_url: Option<String>,
}

fn listed<'a>(entry: &'a Model, accounts: &'a WrittenAccounts) -> ListedEntry<'a> {
    let written = entry.username.as_deref().filter(|name| !name.is_empty());
    ListedEntry {
        entry: ShownEntry {
            username: written.or(accounts.name(&entry.user_id)),
            ..entry.into()
        },
        avatar_url: accounts.picture(&entry.user_id),
    }
}

#[derive(Serialize)]
pub struct EntriesAnswer<'a> {
    pub entries: Vec<ListedEntry<'a>>,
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
    let entries = search!(Entity => GuildId eq data_id.as_str(), desc CreatedAt)
        .limit(MOST_ENTRIES)
        .all(db)
        .await?;
    let user_ids = once_each(entries.iter().map(|entry| entry.user_id.as_str()));
    let profile_data_id = data_server(db, &member.guild_id).await;
    let accounts = written_accounts(db, &profile_data_id, &user_ids, PICTURE).await?;

    let entries = entries
        .iter()
        .map(|entry| listed(entry, &accounts))
        .collect();
    Ok(Json(EntriesAnswer { entries }).into_response())
}

/// `POST /tickets/blacklist`: `{ userId, reason?, durationDays?, allowReopen? }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member).await?;
    let user_id = text(sent.get("userId"));
    if !is_discord_id(user_id) {
        let why = t(BlacklistedMember::INVALID_ID);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let ban = Ban {
        user_id: user_id.to_string(),
        days: number(sent.get("durationDays")),
        reason: BlacklistedMember::reason_in(text(sent.get("reason"))),
        allow_reopen: sent.get("allowReopen") == Some(&Value::Bool(true)),
    };
    keep_out(&engine, &member, data_id, ban).await
}

/// The same from the form of the page.
pub async fn add_sent(
    engine: &AEngine,
    member: &InGuild,
    sent: BlacklistedMember,
    request: &Page,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, member).await?;
    let form = checked(sent, request).await?;
    let ban = Ban {
        user_id: form.user_id(),
        days: form.days(),
        reason: form.reason(),
        allow_reopen: form.allows_reopening(),
    };
    keep_out(engine, member, data_id, ban).await
}

/// Who may not open a ticket any more, whichever way it was sent.
struct Ban {
    user_id: String,
    /// For ever without any.
    days: Option<f64>,
    reason: Option<String>,
    allow_reopen: bool,
}

#[derive(Serialize)]
pub struct SuccessAnswer<'a> {
    pub success: bool,
    pub entry: ShownEntry<'a>,
}

/// Someone already in the list takes the new reason and the new end.
async fn keep_out(
    engine: &AEngine,
    member: &InGuild,
    data_id: String,
    ban: Ban,
) -> Result<Response, Failure> {
    const DAY_MS: f64 = 86_400_000.0;

    let db = &engine.db;
    let Ban {
        user_id,
        days,
        reason,
        allow_reopen,
    } = ban;
    let expires_at = days.filter(|days| *days > 0.0).map(|days| {
        let lasts = days.min(BlacklistedMember::LONGEST_DAYS) * DAY_MS;
        now() + TimeDelta::milliseconds(lasts as i64)
    });
    // Someone Discord doesn't name is kept out under their identifier.
    let account = ask_user(&user_id).await.ok().flatten();
    let username = account.map(|account| account.username);

    let session = &member.session;
    let entry = ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(user_id.clone()),
        username: Set(username.clone()),
        reason: Set(reason.clone()),
        expires_at: Set(expires_at),
        allow_reopen: Set(allow_reopen),
        added_by_user_id: Set(Some(session.user_id.clone())),
        added_by_tag: Set(Some(session.username.clone())),
        ..Default::default()
    };
    let entry = create_or_change(db, entry, &[Column::GuildId, Column::UserId]).await?;

    let name = username.as_deref().unwrap_or(&user_id);
    let mut details = format!("{name} ne peut plus ouvrir de ticket");
    if let Some(until) = &expires_at {
        details.push_str(&format!(" jusqu'au {}", iso_date(until)));
    }
    details.push('.');
    if allow_reopen {
        details.push_str(" Réouverture de ses anciens tickets autorisée.");
    }
    if let Some(reason) = &reason {
        details.push_str(&format!(" Raison : {reason}"));
    }
    let line = journal::Entry {
        module: JOURNAL,
        action: "Blacklist tickets",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, line).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(Json(SuccessAnswer {
        success: true,
        entry: (&entry).into(),
    })
    .into_response())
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
