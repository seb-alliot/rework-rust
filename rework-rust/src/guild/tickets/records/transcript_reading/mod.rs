//! `GET /tickets/transcripts` and `GET /tickets/transcripts/{transcript_id}`:
//! the records kept of the closed tickets, searched down to their messages,
//! then one of them as a conversation, whatever its format (the bot's
//! `transcriptReader.ts` and `transcriptSearch.ts`).
mod kept_conversation;
mod message_search;

use runique::prelude::Serialize;
use std::collections::HashMap;

use runique::sea_orm::{Condition, DerivePartialModel};
use runique::{
    db::sql_dialect::like_pattern,
    prelude::{serde_json::Value, *},
    translation::t,
};

use super::transcripts::{TranscriptInPath, is_transcript_id};
use crate::enter;
use base_web::response::Failure;
use base_writing::{
    format::{IsoDate, iso_date},
    sent_values::{date_in, leading_number},
};
use entities_support::transcript::{Column, Entity};
use guild_core::access::InGuild;
use message_search::{Hits, SHORTEST_SEARCH_IN_MESSAGES, found_in_messages};

pub(crate) use kept_conversation::conversation;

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

#[derive(Serialize)]
pub struct TranscriptReadingAnswer<'a> {
    pub transcripts: Vec<FoundTranscript<'a>>,
    pub total: Option<u64>,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundTranscript<'a> {
    pub hits: Option<&'a Hits>,
    pub id: String,
    pub guild_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub start_message_id: Option<String>,
    pub end_message_id: Option<String>,
    pub start_time: Option<IsoDate>,
    pub end_time: Option<IsoDate>,
    pub created_at: IsoDate,
}

/// The transcripts asked for: by name, by identifier or by what `found` holds, between
/// two dates.
fn wanted(
    data_id: &str,
    searched: &str,
    found: &HashMap<String, Hits>,
    asked: &Asked,
) -> Condition {
    let mut wanted = Condition::all().add(Column::GuildId.eq(data_id));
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
    wanted
}

/// The columns of [`FoundTranscript`], in the order they are read.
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

fn shown_row(row: Row, found: &HashMap<String, Hits>) -> FoundTranscript<'_> {
    let (id, guild_id, channel_id, channel_name, first, last, started, ended, created) = row;
    FoundTranscript {
        hits: found.get(&id),
        id,
        guild_id,
        channel_id,
        channel_name,
        start_message_id: first,
        end_message_id: last,
        start_time: started.map(IsoDate),
        end_time: ended.map(IsoDate),
        created_at: IsoDate(created),
    }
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

    let wanted = wanted(&data_id, searched, &found, &asked);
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

    let transcripts = page.into_iter().map(|row| shown_row(row, &found)).collect();
    Ok(Json(TranscriptReadingAnswer {
        transcripts,
        total,
        limit,
        offset,
    })
    .into_response())
}

/// What the reader needs of a transcript.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Kept {
    id: String,
    channel_name: String,
    format: String,
    html: Option<String>,
    data: Option<Value>,
    start_time: Option<NaiveDateTime>,
    end_time: Option<NaiveDateTime>,
    created_at: NaiveDateTime,
}

#[derive(Serialize)]
pub struct TranscriptAnswer<'a> {
    pub transcript: ShownTranscript<'a>,
    pub conversation: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTranscript<'a> {
    pub id: &'a str,
    pub channel_name: &'a str,
    pub start_time: Option<IsoDate>,
    pub end_time: Option<IsoDate>,
    pub created_at: IsoDate,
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

    let transcript = search!(Entity => Id eq transcript_id.as_str(), GuildId eq data_id)
        .into_select()
        .into_partial_model::<Kept>()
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
        transcript.data,
        &closed,
    );
    Ok(Json(TranscriptAnswer {
        transcript: ShownTranscript {
            id: &transcript.id,
            channel_name: &transcript.channel_name,
            start_time: transcript.start_time.map(IsoDate),
            end_time: transcript.end_time.map(IsoDate),
            created_at: IsoDate(transcript.created_at),
        },
        conversation,
    })
    .into_response())
}
