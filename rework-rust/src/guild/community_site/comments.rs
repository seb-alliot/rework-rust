//! `GET /comments`: what visitors wrote under the pages, for those who
//! moderate them.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{SiteMember, forbidden};
use crate::{
    common::{format::iso_date, request::non_empty, response::Failure},
    entities::{
        site_comment::{Column, Entity, SiteCommentStatus},
        site_page as page,
    },
    guild::network::data_server,
};

const MOST_COMMENTS: u64 = 200;

#[derive(Deserialize)]
pub struct Asked {
    /// `PENDING`, `HIDDEN` or `VISIBLE`; anything else asks for all of them.
    #[serde(default, deserialize_with = "non_empty")]
    pub status: Option<String>,
}

/// `GET /comments?status=`: the latest comments first, each with the title
/// and the address of its page.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    if !member.moderate_comments {
        return Err(forbidden());
    }
    let db = &engine.db;
    // The comments are stored under the server whose data this one uses.
    let data_id = data_server(db, &member.guild_id).await;
    let status = match asked.status.as_deref() {
        Some("PENDING") => Some(SiteCommentStatus::Pending),
        Some("HIDDEN") => Some(SiteCommentStatus::Hidden),
        Some("VISIBLE") => Some(SiteCommentStatus::Visible),
        _ => None,
    };

    let mut comments = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_COMMENTS);
    if let Some(status) = status {
        comments = comments.filter(Column::Status.eq(status));
    }
    let comments = comments.all(db).await?;

    let page_ids: HashSet<&str> = comments
        .iter()
        .map(|comment| comment.page_id.as_str())
        .collect();
    let pages: HashMap<String, (String, String)> = if page_ids.is_empty() {
        HashMap::new()
    } else {
        page::Entity::find()
            .select_only()
            .columns([page::Column::Id, page::Column::Title, page::Column::Slug])
            .filter(page::Column::Id.is_in(page_ids))
            .into_tuple::<(String, String, String)>()
            .all(db)
            .await?
            .into_iter()
            .map(|(id, title, slug)| (id, (title, slug)))
            .collect()
    };

    let comments: Vec<Value> = comments
        .iter()
        .map(|comment| {
            let page = pages
                .get(&comment.page_id)
                .map(|(title, slug)| json!({ "title": title, "slug": slug }));
            json!({
                "id": comment.id,
                "pageId": comment.page_id,
                "authorId": comment.author_id,
                "authorName": comment.author_name,
                "authorAvatar": comment.author_avatar,
                "content": comment.content,
                "status": comment.status.db_value(),
                "moderationReason": comment.moderation_reason,
                "createdAt": iso_date(&comment.created_at),
                "page": page,
            })
        })
        .collect();
    Ok(Json(json!({ "comments": comments })).into_response())
}
