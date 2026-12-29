//! Searching the messages of the transcripts.
use std::collections::HashMap;

use runique::sea_orm::{Condition, ExprTrait, QueryTrait};
use runique::{
    db::sql_dialect::like_pattern,
    prelude::{
        Serialize,
        serde_json::{Map, Value},
        *,
    },
    utils::aliases::ADb,
};

use super::kept_conversation::{HTML_FORMAT, JSON_FORMAT, conversation};
use base_writing::format::iso_date;
use entities_support::transcript::{Column, Entity};
use sea_query::{Alias, extension::postgres::PgExpr};

/// Under that many letters, only the name of the channel is searched.
pub(super) const SHORTEST_SEARCH_IN_MESSAGES: usize = 3;

/// The latest transcripts whose messages are searched: what a keystroke costs.
const MOST_SEARCHED: u64 = 300;

/// The messages given for each transcript found.
const MOST_MESSAGES_SHOWN: usize = 2;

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

/// What was found in the messages of a transcript.
#[derive(Serialize)]
pub struct Hits {
    total: usize,
    messages: Vec<Value>,
    authors: Map<String, Value>,
}

/// The messages of a conversation that hold `needle`, in lower case: how many, the first
/// ones and their authors. `None` without any.
fn hits(mut conversation: Value, needle: &str) -> Option<Hits> {
    let Value::Array(messages) = conversation.get_mut("messages")?.take() else {
        return None;
    };
    let mut total = 0;
    let mut shown = Vec::new();
    for message in messages {
        if str::contains(&text_of(&message).to_lowercase(), needle) {
            total += 1;
            if shown.len() < MOST_MESSAGES_SHOWN {
                shown.push(message);
            }
        }
    }
    if shown.is_empty() {
        return None;
    }
    let mut authors = Map::new();
    for message in &shown {
        let id = message.pointer("/author/id").and_then(Value::as_str);
        let author = id.and_then(|id| Some((id, conversation.get("authors")?.get(id)?)));
        if let Some((id, author)) = author.filter(|(_, author)| !author.is_null()) {
            authors.insert(id.to_string(), author.clone());
        }
    }
    Some(Hits {
        total,
        messages: shown,
        authors,
    })
}

/// For each transcript whose messages hold `searched`, what was found. The
/// database picks candidates among the latest; reading them confirms that a
/// message really holds the word, as the stored JSON also holds keys and
/// identifiers.
pub(super) async fn found_in_messages(
    db: &ADb,
    data_id: &str,
    searched: &str,
) -> Result<HashMap<String, Hits>, DbErr> {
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

    let needle = searched.to_lowercase();
    let now = iso_date(&Utc::now().naive_utc());
    Ok(candidates
        .into_iter()
        .filter_map(|(id, format, html, data)| {
            // The old ones are read as the others: the same excerpts.
            let read = conversation(&format, html.as_deref(), data, &now);
            Some((id, hits(read, &needle)?))
        })
        .collect())
}
