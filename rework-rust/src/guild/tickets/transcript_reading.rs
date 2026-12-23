//! `GET /tickets/transcripts` and `GET /tickets/transcripts/{transcript_id}`:
//! the records kept of the closed tickets, searched down to their messages,
//! then one of them as a conversation, whatever its format (the bot's
//! `transcriptReader.ts` and `transcriptSearch.ts`).
use std::collections::HashMap;

use runique::{
    db::sql_dialect::like_pattern,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::{Condition, ExprTrait, QueryTrait};
use sea_query::{Alias, extension::postgres::PgExpr};

use super::{
    enter,
    old_transcript_page::{self, OldMessage},
    transcripts::{TranscriptInPath, is_transcript_id},
};
use crate::{
    common::{
        format::iso_date,
        response::Failure,
        sent_values::{date_in, leading_number},
    },
    entities::transcript::{Column, Entity},
    guild::access::InGuild,
};

const JSON_FORMAT: &str = "json";
const HTML_FORMAT: &str = "html";
/// Under that many letters, only the name of the channel is searched.
const SHORTEST_SEARCH_IN_MESSAGES: usize = 3;
/// The latest transcripts whose messages are searched: what a keystroke costs.
const MOST_SEARCHED: u64 = 300;
/// The messages given for each transcript found.
const MOST_MESSAGES_SHOWN: usize = 2;
const USUAL_PAGE: i64 = 50;
const LARGEST_PAGE: i64 = 200;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Asked {
    q: String,
    from: String,
    to: String,
    limit: String,
    offset: String,
    include_total: Option<String>,
}

/// The data of a transcript; `None` for an old one, or one that can't be read.
fn data_of<'a>(format: &str, data: Option<&'a Value>) -> Option<&'a Value> {
    data.filter(|data| {
        format == JSON_FORMAT
            && data.get("version").and_then(Value::as_f64) == Some(1.0)
            && data.get("messages").is_some_and(Value::is_array)
    })
}

/// An old transcript as a conversation. Its page keeps no identifier: each
/// name becomes an author of its own (1, 2…), and its pictures attachments.
fn old_conversation(messages: Vec<OldMessage>, fallback_date: &str) -> Value {
    let mut author_ids: HashMap<String, String> = HashMap::new();
    let mut authors = Map::new();
    let shown: Vec<Value> = messages
        .into_iter()
        .enumerate()
        .map(|(at, message)| {
            let author_id = match author_ids.get(&message.username) {
                Some(known) => known.clone(),
                None => {
                    // A number: the reader draws the usual avatar from it.
                    let new = (author_ids.len() + 1).to_string();
                    author_ids.insert(message.username.clone(), new.clone());
                    let author = json!({
                        "displayName": message.username,
                        "avatarUrl": message.avatar_url,
                        "bot": message.is_bot,
                        "verified": false,
                    });
                    authors.insert(new.clone(), author);
                    new
                }
            };
            let mut author = json!({
                "id": author_id,
                "username": message.username,
                "global_name": message.username,
                "discriminator": "0",
                "avatar": null,
            });
            if message.is_bot {
                author["bot"] = Value::Bool(true);
            }
            let attachments: Vec<Value> = message
                .image_urls
                .iter()
                .enumerate()
                .map(|(picture, address)| {
                    let without_query = address.split('?').next().unwrap_or_default();
                    let name = without_query.rsplit('/').next().unwrap_or_default();
                    json!({
                        "id": format!("transcript-{at}-{picture}"),
                        "filename": if name.is_empty() { "image.png" } else { name },
                        "url": address,
                        "proxy_url": address,
                        "size": 0,
                        "content_type": "image/png",
                    })
                })
                .collect();
            json!({
                "id": format!("transcript-{at}"),
                "channel_id": "transcript",
                "type": 0,
                "author": author,
                "content": message.content,
                "timestamp": message.created_at.as_deref().unwrap_or(fallback_date),
                "edited_timestamp": null,
                "tts": false,
                "mention_everyone": false,
                "mentions": [],
                "mention_roles": [],
                "attachments": attachments,
                "embeds": message.embeds,
                "pinned": false,
            })
        })
        .collect();
    json!({ "messages": shown, "entities": {}, "authors": authors })
}

/// The conversation of a transcript, whatever its format. `fallback_date`
/// dates the old messages whose date can't be read.
pub(super) fn conversation(
    format: &str,
    html: Option<&str>,
    data: Option<&Value>,
    fallback_date: &str,
) -> Value {
    if let Some(data) = data_of(format, data) {
        let mut kept = Map::new();
        for part in ["messages", "entities", "authors"] {
            if let Some(stored) = data.get(part) {
                kept.insert(part.to_string(), stored.clone());
            }
        }
        return Value::Object(kept);
    }
    let messages = html
        .filter(|html| !html.is_empty())
        .map(old_transcript_page::messages_in)
        .unwrap_or_default();
    old_conversation(messages, fallback_date)
}

/// What a message says: its text, then the title and the description of its
/// embeds.
fn text_of(message: &Value) -> String {
    let embeds = message.get("embeds").and_then(Value::as_array);
    let of_embeds = embeds
        .into_iter()
        .flatten()
        .flat_map(|embed| [embed.get("title"), embed.get("description")]);
    std::iter::once(message.get("content"))
        .chain(of_embeds)
        .filter_map(|part| part?.as_str())
        .filter(|part| !part.is_empty())
        .collect::<Vec<&str>>()
        .join("\n")
}

/// The messages of a conversation that hold `searched`, whatever the case:
/// how many, the first ones and their authors. `None` without any.
fn hits(conversation: &Value, searched: &str) -> Option<Value> {
    let needle = searched.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    let found: Vec<&Value> = conversation
        .get("messages")?
        .as_array()?
        .iter()
        .filter(|message| str::contains(&text_of(message).to_lowercase(), &needle))
        .collect();
    if found.is_empty() {
        return None;
    }
    let shown = &found[..Ord::min(found.len(), MOST_MESSAGES_SHOWN)];
    let mut authors = Map::new();
    for message in shown {
        let id = message.pointer("/author/id").and_then(Value::as_str);
        let author = id.and_then(|id| Some((id, conversation.get("authors")?.get(id)?)));
        if let Some((id, author)) = author.filter(|(_, author)| !author.is_null()) {
            authors.insert(id.to_string(), author.clone());
        }
    }
    Some(json!({ "total": found.len(), "messages": shown, "authors": authors }))
}

/// For each transcript whose messages hold `searched`, what was found. The
/// database picks candidates among the latest; reading them confirms that a
/// message really holds the word, as the stored JSON also holds keys and
/// identifiers.
async fn found_in_messages(
    db: &ADb,
    data_id: &str,
    searched: &str,
) -> Result<HashMap<String, Value>, DbErr> {
    let like = like_pattern("%", searched, "%");
    // routes/dashboard/modules/tickets.ts, GET /tickets/transcripts
    // (`$queryRaw`): among the 300 latest of the server, those whose JSON
    // (`data::text`) or page (`html`) holds the word (ILIKE).
    let latest = Entity::find()
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(data_id))
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_SEARCHED)
        .into_query();
    let in_data = Expr::col(Column::Data.as_column_ref())
        .cast_as(Alias::new("text"))
        .ilike(like.clone());
    let holds = Condition::any()
        .add(
            Condition::all()
                .add(Column::Format.eq(JSON_FORMAT))
                .add(in_data),
        )
        .add(
            Condition::all()
                .add(Column::Format.eq(HTML_FORMAT))
                .add(Column::Html.ilike(like)),
        );
    let candidates = Entity::find()
        .select_only()
        .columns([Column::Id, Column::Format, Column::Html, Column::Data])
        .filter(Column::Id.in_subquery(latest))
        .filter(holds)
        .into_tuple::<(String, String, Option<String>, Option<Value>)>()
        .all(db)
        .await?;

    let now = iso_date(&Utc::now().naive_utc());
    Ok(candidates
        .into_iter()
        .filter_map(|(id, format, html, data)| {
            // The old ones are read as the others: the same excerpts.
            let read = conversation(&format, html.as_deref(), data.as_ref(), &now);
            Some((id, hits(&read, searched)?))
        })
        .collect())
}

/// `GET /tickets/transcripts`: `?q=`, `?from=`, `?to=`, `?limit=`, `?offset=`
/// and `?includeTotal=false`, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let searched = asked.q.trim();
    let limit = leading_number(&asked.limit)
        .filter(|limit| *limit != 0)
        .unwrap_or(USUAL_PAGE)
        .clamp(1, LARGEST_PAGE);
    let offset = Ord::max(leading_number(&asked.offset).unwrap_or(0), 0);
    let counted = asked.include_total.as_deref() != Some("false");

    let found = if searched.chars().count() >= SHORTEST_SEARCH_IN_MESSAGES {
        found_in_messages(db, &data_id, searched).await?
    } else {
        HashMap::new()
    };

    let mut wanted = Condition::all().add(Column::GuildId.eq(data_id.as_str()));
    if !searched.is_empty() {
        let like = like_pattern("%", searched, "%");
        let mut named = Condition::any()
            .add(Column::ChannelName.ilike(like.clone()))
            .add(Column::ChannelId.like(like.clone()))
            .add(Column::Id.like(like));
        if !found.is_empty() {
            named = named.add(Column::Id.is_in(found.keys().map(String::as_str)));
        }
        wanted = wanted.add(named);
    }
    if let Some(from) = date_in(&asked.from) {
        wanted = wanted.add(Column::CreatedAt.gte(from));
    }
    if let Some(to) = date_in(&asked.to) {
        wanted = wanted.add(Column::CreatedAt.lte(to));
    }

    type Row = (
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
        NaiveDateTime,
    );
    let page = Entity::find()
        .select_only()
        .columns([
            Column::Id,
            Column::GuildId,
            Column::ChannelId,
            Column::ChannelName,
            Column::StartMessageId,
            Column::EndMessageId,
            Column::StartTime,
            Column::EndTime,
            Column::CreatedAt,
        ])
        .filter(wanted.clone())
        .order_by_desc(Column::CreatedAt)
        .offset(offset.unsigned_abs())
        .limit(limit.unsigned_abs())
        .into_tuple::<Row>()
        .all(db);
    let total = async {
        if counted {
            Entity::find().filter(wanted).count(db).await.map(Some)
        } else {
            Ok(None)
        }
    };
    let (page, total) = tokio::try_join!(page, total)?;

    let transcripts: Vec<Value> = page
        .into_iter()
        .map(|row| {
            let (id, guild_id, channel_id, channel_name, first, last, started, ended, created) =
                row;
            json!({
                "hits": found.get(&id),
                "id": id,
                "guildId": guild_id,
                "channelId": channel_id,
                "channelName": channel_name,
                "startMessageId": first,
                "endMessageId": last,
                "startTime": started.as_ref().map(iso_date),
                "endTime": ended.as_ref().map(iso_date),
                "createdAt": iso_date(&created),
            })
        })
        .collect();
    Ok(Json(json!({
        "transcripts": transcripts,
        "total": total,
        "limit": limit,
        "offset": offset,
    }))
    .into_response())
}

/// `GET /tickets/transcripts/{transcript_id}`: one transcript as the reader
/// of the dashboard draws it.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TranscriptInPath { transcript_id }): Path<TranscriptInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    if !is_transcript_id(&transcript_id) {
        let why = t("api.transcript_id_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let transcript = Entity::find_by_id(transcript_id.as_str())
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    let Some(transcript) = transcript else {
        let why = t("api.transcript_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let closed = iso_date(
        transcript
            .end_time
            .as_ref()
            .unwrap_or(&transcript.created_at),
    );
    let conversation = conversation(
        &transcript.format,
        transcript.html.as_deref(),
        transcript.data.as_ref(),
        &closed,
    );
    Ok(Json(json!({
        "transcript": {
            "id": transcript.id,
            "channelName": transcript.channel_name,
            "startTime": transcript.start_time.as_ref().map(iso_date),
            "endTime": transcript.end_time.as_ref().map(iso_date),
            "createdAt": iso_date(&transcript.created_at),
        },
        "conversation": conversation,
    }))
    .into_response())
}
