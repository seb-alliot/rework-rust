//! `GET /starboard/entries`: every message the members voted for, those the
//! staff took off included.
use chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t};

use super::{STARBOARD, ShownEntry, entries_as_json};
use base_database::db::now;
use base_web::{page_cursor, request::non_empty, response::Failure};
use base_writing::format::is_discord_id;
use entities_progression::starboard_entry::{Column, Entity};
use guild_core::{access::InGuild, features::sections::Sections};

const PAGE: usize = 24;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    /// `week`, `month` or `all`.
    #[serde(default, deserialize_with = "non_empty")]
    period: Option<String>,
    /// `recent` or `score`.
    #[serde(default, deserialize_with = "non_empty")]
    sort: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    channel_id: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    author_id: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntriesAnswer<'a> {
    pub entries: Vec<ShownEntry<'a>>,
    pub next_cursor: Option<String>,
}

/// `GET /starboard/entries?period=&sort=&channelId=&authorId=&cursor=`, the
/// latest first or the best first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, STARBOARD).await?;
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    let days = match asked.period.as_deref() {
        None | Some("all") => None,
        Some("week") => Some(7),
        Some("month") => Some(30),
        Some(_) => return Err(refused("api.period_invalid")),
    };
    let by_score = match asked.sort.as_deref() {
        None | Some("recent") => false,
        Some("score") => true,
        Some(_) => return Err(refused("api.sort_invalid")),
    };
    let is_wrong = |id: &Option<String>| id.as_deref().is_some_and(|id| !is_discord_id(id));
    if is_wrong(&asked.channel_id) {
        return Err(refused("api.channel_identifier_invalid"));
    }
    if is_wrong(&asked.author_id) {
        return Err(refused("api.member_identifier_invalid"));
    }
    // The cursor goes with the order: a score or a date.
    let after = match asked.cursor.as_deref() {
        None => None,
        Some(cursor) => {
            let after = if by_score {
                page_cursor::after_score(cursor)
                    .map(|after| after.under(Column::PeakScore, Column::Id))
            } else {
                page_cursor::after_date(cursor)
                    .map(|after| after.under(Column::CreatedAt, Column::Id))
            };
            Some(after.ok_or_else(|| refused("api.cursor_invalid"))?)
        }
    };

    let guild_id = member.guild_id.as_str();
    let order = if by_score {
        Column::PeakScore
    } else {
        Column::CreatedAt
    };
    let mut entries = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .order_by_desc(order)
        .order_by_desc(Column::Id)
        .limit(PAGE as u64 + 1);
    if let Some(days) = days {
        entries = entries.filter(Column::CreatedAt.gte(now() - TimeDelta::days(days)));
    }
    if let Some(channel_id) = asked.channel_id.as_deref() {
        entries = entries.filter(Column::ChannelId.eq(channel_id));
    }
    if let Some(author_id) = asked.author_id.as_deref() {
        entries = entries.filter(Column::AuthorId.eq(author_id));
    }
    if let Some(after) = after {
        entries = entries.filter(after);
    }
    let mut entries = entries.all(db).await?;
    // One more line than shown says whether the list goes on.
    let goes_on = entries.len() > PAGE;
    entries.truncate(PAGE);
    let next = entries.last().filter(|_| goes_on).map(|last| {
        if by_score {
            page_cursor::of_score(last.peak_score, &last.id)
        } else {
            page_cursor::of_date(&last.created_at, &last.id)
        }
    });

    Ok(Json(EntriesAnswer {
        entries: entries_as_json(db, guild_id, &entries).await?,
        next_cursor: next,
    })
    .into_response())
}
