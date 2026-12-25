//! Looking for a recorded message.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{db::sql_dialect::like_pattern, prelude::*, utils::aliases::ADb};
use sea_orm::QueryTrait;
use sea_query::{Asterisk, Func, Order, Query as Statement};

use base::common::{web::sent_values::date_in, writing::format::iso_date};
use entities_measures::message_log::{Column, Entity, Model};

/// Past it, the search says "more than": counting them all would read every
/// message of the server.
const MOST_COUNTED: i64 = 1000;
const USUAL_PAGE: u64 = 50;
const LONGEST_PAGE: u64 = 100;
/// The channels offered, a renamed one counting once for each of its names.
const MOST_CHANNELS: u64 = 200;

/// What to look for. An empty field asks for nothing.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Search {
    pub q: String,
    pub channel_id: String,
    pub author_id: String,
    /// `true` or `false`, both when empty.
    pub is_bot: String,
    pub has_attachment: String,
    pub include_deleted: String,
    pub from: String,
    pub to: String,
    /// `asc` for the oldest first.
    pub order: String,
    pub limit: String,
    pub offset: String,
}

impl Search {
    fn matching(&self, guild_id: &str) -> Select<Entity> {
        let mut messages = Entity::find().filter(Column::GuildId.eq(guild_id));
        let text = self.q.trim();
        if !text.is_empty() {
            // On the column itself: `lower(content)` would miss its index.
            messages = messages.filter(Column::Content.ilike(like_pattern("%", text, "%")));
        }
        for (column, id) in [
            (Column::ChannelId, self.channel_id.trim()),
            (Column::AuthorId, self.author_id.trim()),
        ] {
            if !id.is_empty() {
                messages = messages.filter(column.eq(id));
            }
        }
        if let Ok(is_bot) = self.is_bot.parse::<bool>() {
            messages = messages.filter(Column::IsBot.eq(is_bot));
        }
        if self.has_attachment == "true" {
            messages = messages.filter(Column::HasAttachment.eq(true));
        }
        if self.include_deleted != "true" {
            messages = messages.filter(Column::DeletedAt.is_null());
        }
        if let Some(from) = date_in(&self.from) {
            messages = messages.filter(Column::CreatedAt.gte(from));
        }
        if let Some(to) = date_in(&self.to) {
            messages = messages.filter(Column::CreatedAt.lte(to));
        }
        messages
    }
}

/// A page of the messages `search` asks for.
pub async fn find_messages(db: &ADb, guild_id: &str, search: &Search) -> Result<Value, DbErr> {
    let size = search
        .limit
        .parse()
        .ok()
        .filter(|size| *size > 0)
        .unwrap_or(USUAL_PAGE)
        .min(LONGEST_PAGE);
    let offset = search.offset.parse::<u32>().unwrap_or_default();
    let order = if search.order == "asc" {
        Order::Asc
    } else {
        Order::Desc
    };
    let matching = search.matching(guild_id);
    // One more than the page tells whether there is a next one.
    let page = matching
        .clone()
        .order_by(Column::CreatedAt, order)
        .offset(u64::from(offset))
        .limit(size + 1)
        .all(db);
    let (mut messages, counted) = tokio::try_join!(page, count(db, matching))?;
    let has_more = messages.len() as u64 > size;
    if has_more {
        messages.pop();
    }
    Ok(json!({
        "messages": messages.iter().map(message_as_json).collect::<Vec<_>>(),
        "total": counted.min(MOST_COUNTED),
        "totalCapped": counted > MOST_COUNTED,
        "hasMore": has_more,
        "limit": size,
        "offset": offset,
    }))
}

/// How many messages match, counted no further than one past `MOST_COUNTED`.
async fn count(db: &ADb, matching: Select<Entity>) -> Result<i64, DbErr> {
    let matching = matching
        .select_only()
        .column(Column::Id)
        .limit(MOST_COUNTED as u64 + 1)
        .into_query();
    let counting = Statement::select()
        .expr_as(Func::count(Expr::col(Asterisk)), "found")
        .from_subquery(matching, "matching")
        .to_owned();
    match db.query_one(&counting).await? {
        Some(row) => row.try_get("", "found"),
        None => Ok(0),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMessage {
    pub id: String,
    pub guild_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub message_id: String,
    pub author_id: String,
    pub author_name: String,
    pub author_avatar: Option<String>,
    pub is_bot: bool,
    pub content: String,
    pub attachments: Option<Value>,
    pub embed_count: i32,
    pub has_attachment: bool,
    pub mentioned_user_ids: Vec<String>,
    pub replied_to_author_id: Option<String>,
    pub created_at: String,
    pub edited_at: Option<String>,
    pub deleted_at: Option<String>,
    pub logged_at: String,
}

fn message_as_json(message: &Model) -> ShownMessage {
    ShownMessage {
        id: message.id.clone(),
        guild_id: message.guild_id.clone(),
        channel_id: message.channel_id.clone(),
        channel_name: message.channel_name.clone(),
        message_id: message.message_id.clone(),
        author_id: message.author_id.clone(),
        author_name: message.author_name.clone(),
        author_avatar: message.author_avatar.clone(),
        is_bot: message.is_bot,
        content: message.content.clone(),
        attachments: message.attachments.clone(),
        embed_count: message.embed_count,
        has_attachment: message.has_attachment,
        mentioned_user_ids: message
            .mentioned_user_ids
            .as_deref()
            .unwrap_or_default()
            .to_vec(),
        replied_to_author_id: message.replied_to_author_id.clone(),
        created_at: iso_date(&message.created_at),
        edited_at: message.edited_at.as_ref().map(iso_date),
        deleted_at: message.deleted_at.as_ref().map(iso_date),
        logged_at: iso_date(&message.logged_at),
    }
}

struct Channel {
    id: String,
    name: String,
    messages: i64,
    last_message: Option<NaiveDateTime>,
}

/// The channels with a recorded message, the busiest first; those where the
/// member `author_id` posted, unless it is empty.
pub async fn channels(db: &ADb, guild_id: &str, author_id: &str) -> Result<Value, DbErr> {
    let mut messages = Entity::find()
        .select_only()
        .columns([Column::ChannelId, Column::ChannelName])
        .column_as(Column::Id.count(), "messages")
        .column_as(Column::CreatedAt.max(), "last_message")
        .filter(Column::GuildId.eq(guild_id));
    if !author_id.is_empty() {
        messages = messages.filter(Column::AuthorId.eq(author_id));
    }
    let names: Vec<(String, String, i64, Option<NaiveDateTime>)> = messages
        .group_by(Column::ChannelId)
        .group_by(Column::ChannelName)
        .order_by_desc(Column::Id.count())
        .limit(MOST_CHANNELS)
        .into_tuple()
        .all(db)
        .await?;

    // A message keeps the name its channel had: the latest one is shown.
    let mut channels: Vec<Channel> = Vec::new();
    for (id, name, messages, last_message) in names {
        let Some(known) = channels.iter_mut().find(|known| known.id == id) else {
            channels.push(Channel {
                id,
                name,
                messages,
                last_message,
            });
            continue;
        };
        known.messages += messages;
        if last_message > known.last_message {
            known.name = name;
            known.last_message = last_message;
        }
    }
    channels.sort_by_key(|channel| std::cmp::Reverse(channel.messages));
    let channels: Vec<_> = channels
        .into_iter()
        .map(|channel| {
            json!({
                "channelId": channel.id,
                "channelName": channel.name,
                "count": channel.messages,
            })
        })
        .collect();
    Ok(json!({ "channels": channels }))
}
