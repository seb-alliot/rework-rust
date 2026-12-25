//! `GET /comments`: what visitors wrote under the pages, for those who
//! moderate them.
use runique::prelude::Serialize;
use runique::prelude::*;

use super::{SiteMember, forbidden};
use base::common::{
    web::{request::non_empty, response::Failure},
    writing::format::iso_date,
};
use entities_websites::{
    site_comment::{Column, Entity, SiteCommentStatus},
    site_page as page,
};
use guild_core::network::data_server;

const MOST_COMMENTS: u64 = 200;

#[derive(Deserialize)]
pub struct Asked {
    /// `PENDING`, `HIDDEN` or `VISIBLE`; anything else asks for all of them.
    #[serde(default, deserialize_with = "non_empty")]
    pub status: Option<String>,
}

#[derive(Serialize)]
pub struct CommentsAnswer<'a> {
    pub comments: Vec<ShownComments<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownComments<'a> {
    pub id: &'a str,
    pub page_id: &'a str,
    pub author_id: &'a str,
    pub author_name: &'a str,
    pub author_avatar: Option<&'a str>,
    pub content: &'a str,
    pub status: &'a str,
    pub moderation_reason: Option<&'a str>,
    pub created_at: String,
    pub page: Option<ListedComment<'a>>,
}

#[derive(Serialize)]
pub struct ListedComment<'a> {
    pub title: &'a str,
    pub slug: &'a str,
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

    let comments: Vec<_> = comments
        .iter()
        .map(|comment| {
            let page = pages
                .get(&comment.page_id)
                .map(|(title, slug)| ListedComment { title, slug });
            ShownComments {
                id: &comment.id,
                page_id: &comment.page_id,
                author_id: &comment.author_id,
                author_name: &comment.author_name,
                author_avatar: comment.author_avatar.as_deref(),
                content: &comment.content,
                status: comment.status.db_value(),
                moderation_reason: comment.moderation_reason.as_deref(),
                created_at: iso_date(&comment.created_at),
                page,
            }
        })
        .collect();
    Ok(Json(CommentsAnswer { comments }).into_response())
}
