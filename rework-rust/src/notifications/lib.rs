//! `/api/dashboard/notifications`: the member's inbox, all servers together.
//! They only ever reach their own notifications.
mod answers;
mod direct_message;
mod inbox;
pub mod kinds;
pub mod preferences;
mod queue;
mod routes;
pub mod sending;

pub use answers::{NotificationsAnswer, ShownNotification, UpdatedAnswer};
pub use routes::routes;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::Condition;
use runique::translation::t;
use runique::{prelude::*, utils::aliases::ADb};

use base_auth::signed_in::SignedIn;
use base_database::db::now;
use base_web::{
    request::{JsonBody, non_empty, valid_discord_id},
    response::{Failure, json_error},
};
use base_writing::format::{is_discord_id, iso_date};
use entities_settings::notification::{ActiveModel, Column, Entity, Model};
use guild_core::{notifications::unread::unread, user::guilds};
pub use notification_categories::{CATEGORIES, is_category};

/// What the inbox shows: a filter, and where the last page ended.
#[derive(Deserialize, Default)]
pub struct InboxQuery {
    #[serde(default, deserialize_with = "non_empty")]
    limit: Option<String>,
    /// `unread` or `archived`; the others are shown otherwise.
    #[serde(default, deserialize_with = "non_empty")]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "valid_discord_id")]
    pub guild: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    pub category: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    cursor: Option<String>,
}

const PAGE: u64 = 30;
const MAX_PAGE: u64 = 50;

/// A page of the inbox, and the notification the next one starts after.
pub struct Inbox {
    pub notifications: Vec<Model>,
    pub next: Option<String>,
}

/// A page of the inbox, with what is left to read on each server.
pub async fn list(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Query(asked): Query<InboxQuery>,
) -> Result<Response, Failure> {
    let (inbox, unread) = tokio::try_join!(
        read_inbox(&engine.db, &session.user_id, &asked),
        unread(&engine.db, &session.user_id),
    )?;
    let page = &inbox.notifications;

    let guilds = if page.is_empty() {
        None
    } else {
        // The dashboard knows most names: the list goes without them.
        guilds::of_bot()
            .await
            .inspect_err(|error| tracing::warn!(%error, "noms des serveurs indisponibles"))
            .ok()
    };
    let of_page: HashSet<&str> = page.iter().map(|entry| entry.guild_id.as_str()).collect();
    let names: HashMap<&str, &String> = guilds
        .iter()
        .flat_map(|guilds| guilds.iter())
        .filter(|guild| of_page.contains(guild.id.as_str()))
        .map(|guild| (guild.id.as_str(), &guild.name))
        .collect();
    let notifications: Vec<_> = page
        .iter()
        .map(|entry| shown(entry, names.get(entry.guild_id.as_str()).copied()))
        .collect();
    Ok(Json(NotificationsAnswer {
        notifications,
        next_cursor: inbox.next.as_deref(),
        unread: unread.values().sum::<i64>(),
        unread_by_guild: unread,
    })
    .into_response())
}

/// `PATCH /{id}`: reads or archives a notification, or takes it back.
pub async fn update(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(id): Path<String>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let asked = |key: &str| body.get(key).and_then(Value::as_bool);
    let now = now();
    let mut changes = ActiveModel {
        updated_at: Set(now),
        ..Default::default()
    };
    if let Some(read) = asked("read") {
        changes.is_read = Set(read);
    }
    if let Some(archived) = asked("archived") {
        changes.archived_at = Set(archived.then_some(now));
        // Once put away, it no longer counts as unread.
        if archived {
            changes.is_read = Set(true);
        }
    }
    let updated = Entity::update_many()
        .set(changes)
        .filter(Column::Id.eq(id))
        .filter(Column::UserId.eq(session.user_id.as_str()))
        .exec(&engine.db)
        .await?;
    Ok(answer_if_changed(updated.rows_affected))
}

/// `DELETE /{id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(id): Path<String>,
) -> Result<Response, Failure> {
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(id))
        .filter(Column::UserId.eq(session.user_id.as_str()))
        .exec(&engine.db)
        .await?;
    Ok(answer_if_changed(removed.rows_affected))
}

/// `POST /read-all`: reads them all, or those of the server `guildId`.
pub async fn read_all(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let mut unread = Entity::update_many()
        .set(ActiveModel {
            is_read: Set(true),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::UserId.eq(session.user_id.as_str()))
        .filter(Column::IsRead.eq(false));
    let guild_id = body.get("guildId").and_then(Value::as_str);
    if let Some(guild_id) = guild_id.filter(|id| is_discord_id(id)) {
        unread = unread.filter(Column::GuildId.eq(guild_id));
    }
    let updated = unread.exec(&engine.db).await?.rows_affected;
    Ok(Json(UpdatedAnswer { updated }).into_response())
}

/// The page of the member's inbox the query asks for.
pub async fn read_inbox(db: &ADb, user_id: &str, asked: &InboxQuery) -> Result<Inbox, DbErr> {
    let size = asked
        .limit
        .as_deref()
        .and_then(|limit| limit.parse().ok())
        .filter(|limit| *limit > 0)
        .unwrap_or(PAGE)
        .min(MAX_PAGE);
    // One more than the page tells whether there is a next one.
    let mut notifications = find(db, user_id, asked, size + 1).await?;
    let has_next = notifications.len() as u64 > size;
    if has_next {
        notifications.pop();
    }
    let next = notifications
        .last()
        .filter(|_| has_next)
        .map(|last| last.id.clone());
    Ok(Inbox {
        notifications,
        next,
    })
}

/// The latest notifications the query asks for, after its cursor if it has one.
async fn find(
    db: &ADb,
    user_id: &str,
    asked: &InboxQuery,
    limit: u64,
) -> Result<Vec<Model>, DbErr> {
    let status = asked.status.as_deref();
    let mine = || search!(Entity => UserId eq user_id).into_select();
    let mut query = mine().filter(if status == Some("archived") {
        Column::ArchivedAt.is_not_null()
    } else {
        Column::ArchivedAt.is_null()
    });
    if status == Some("unread") {
        query = query.filter(Column::IsRead.eq(false));
    }
    if let Some(guild_id) = &asked.guild {
        query = query.filter(Column::GuildId.eq(guild_id));
    }
    if let Some(category) = asked.category.as_deref().filter(|c| is_category(c)) {
        query = query.filter(Column::Category.eq(category));
    }
    if let Some(cursor) = &asked.cursor {
        // Deleted since the last page: nothing says where to go on from.
        let last: Option<NaiveDateTime> = mine()
            .select_only()
            .column(Column::UpdatedAt)
            .filter(Column::Id.eq(cursor))
            .into_tuple()
            .one(db)
            .await?;
        let Some(last) = last else {
            return Ok(Vec::new());
        };
        query = query.filter(
            Condition::any().add(Column::UpdatedAt.lt(last)).add(
                Condition::all()
                    .add(Column::UpdatedAt.eq(last))
                    .add(Column::Id.lt(cursor)),
            ),
        );
    }
    query
        .order_by_desc(Column::UpdatedAt)
        .order_by_desc(Column::Id)
        .limit(limit)
        .all(db)
        .await
}

fn shown<'a>(entry: &'a Model, guild_name: Option<&'a String>) -> ShownNotification<'a> {
    ShownNotification {
        id: &entry.id,
        guild_id: &entry.guild_id,
        guild_name,
        user_id: &entry.user_id,
        kind: &entry.kind,
        category: &entry.category,
        title: &entry.title,
        message: &entry.message,
        kind_field: &entry.notification_type,
        link: entry.link.as_deref(),
        actor_id: entry.actor_id.as_deref(),
        group_key: entry.group_key.as_deref(),
        count: entry.count,
        data: entry.data.as_ref(),
        is_read: entry.is_read,
        archived_at: entry.archived_at.as_ref().map(iso_date),
        created_at: iso_date(&entry.created_at),
        updated_at: iso_date(&entry.updated_at),
    }
}

fn answer_if_changed(rows: u64) -> Response {
    if rows == 0 {
        return json_error(StatusCode::NOT_FOUND, &t("api.notification_not_found"));
    }
    Json(json!({ "ok": true })).into_response()
}
