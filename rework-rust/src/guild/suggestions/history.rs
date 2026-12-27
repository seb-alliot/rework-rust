//! `GET /suggestions/list`: every suggestion, the latest first.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::{DECIDED, Listed, PENDING, SUGGESTIONS, suggestions_as_json};
use base_web::{page_cursor, request::non_empty, response::Failure};
use base_writing::{format::is_discord_id, sent_values::length};
use entities_community_life::suggestion::{Column, Entity};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

const PAGE: usize = 25;
const LONGEST_CATEGORY: usize = 32;
/// Asks for those without a category.
const WITHOUT: &str = "none";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    status: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    user_id: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    category: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    cursor: Option<String>,
}

/// `GET /suggestions/list?status=&userId=&category=&cursor=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, SUGGESTIONS).await?;
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    let category = asked.category.as_deref();
    if category.is_some_and(|category| length(category) > LONGEST_CATEGORY) {
        return Err(refused("api.category_invalid"));
    }
    let status = asked.status.as_deref();
    if status.is_some_and(|status| status != PENDING && !DECIDED.contains(&status)) {
        return Err(refused("api.link_status_invalid"));
    }
    let user_id = asked.user_id.as_deref();
    if user_id.is_some_and(|id| !is_discord_id(id)) {
        return Err(refused("api.member_identifier_invalid"));
    }
    let after = match asked.cursor.as_deref() {
        Some(cursor) => {
            Some(page_cursor::after_date(cursor).ok_or_else(|| refused("api.cursor_invalid"))?)
        }
        None => None,
    };

    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let mut suggestions =
        search!(Entity => GuildId eq data_id, desc CreatedAt, desc Id).limit(PAGE as u64 + 1);
    if let Some(status) = status {
        suggestions = suggestions.filter(Column::Status.eq(status));
    }
    if let Some(user_id) = user_id {
        suggestions = suggestions.filter(Column::UserId.eq(user_id));
    }
    suggestions = match category {
        None => suggestions,
        Some(WITHOUT) => suggestions.filter(Column::Category.is_null()),
        Some(category) => suggestions.filter(Column::Category.eq(category)),
    };
    if let Some(after) = after {
        suggestions = suggestions.filter(after.under(Column::CreatedAt, Column::Id));
    }
    let mut suggestions = suggestions
        .into_select()
        .into_partial_model::<Listed>()
        .all(db)
        .await?;
    // One more line than shown says whether the list goes on.
    let goes_on = suggestions.len() > PAGE;
    suggestions.truncate(PAGE);
    let next = suggestions
        .last()
        .filter(|_| goes_on)
        .map(|last| page_cursor::of_date(&last.created_at, &last.id));

    let shown = suggestions_as_json(db, guild_id, suggestions).await?;
    Ok(Json(json!({ "suggestions": shown, "nextCursor": next })).into_response())
}
