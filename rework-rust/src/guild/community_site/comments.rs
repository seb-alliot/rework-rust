//! `/comments`: what visitors wrote under the pages, for those who moderate
//! them.
use runique::prelude::{Serialize, serde_json::json, *};
use runique::sea_orm::{JoinType, RelationDef};

use super::{SiteMember, forbidden};
use base_web::{request::non_empty, response::Failure};
use base_writing::format::iso_date;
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

    type Row = (
        String,
        String,
        String,
        String,
        Option<String>,
        String,
        SiteCommentStatus,
        Option<String>,
        NaiveDateTime,
        Option<String>,
        Option<String>,
    );
    let to_page: RelationDef = Entity::belongs_to(page::Entity)
        .from(Column::PageId)
        .to(page::Column::Id)
        .into();
    let mut comments = search!(Entity => GuildId eq data_id, desc CreatedAt)
        .into_select()
        .select_only()
        .columns([
            Column::Id,
            Column::PageId,
            Column::AuthorId,
            Column::AuthorName,
            Column::AuthorAvatar,
            Column::Content,
            Column::Status,
            Column::ModerationReason,
            Column::CreatedAt,
        ])
        .column_as(page::Column::Title, "page_title")
        .column_as(page::Column::Slug, "page_slug")
        .join(JoinType::LeftJoin, to_page)
        .limit(MOST_COMMENTS);
    if let Some(status) = status {
        comments = comments.filter(Column::Status.eq(status));
    }
    let comments: Vec<Row> = comments.into_tuple().all(db).await?;

    let comments: Vec<_> = comments
        .iter()
        .map(
            |(id, page_id, author_id, name, avatar, content, status, reason, at, title, slug)| {
                let page = title.as_deref().zip(slug.as_deref());
                ShownComments {
                    id,
                    page_id,
                    author_id,
                    author_name: name,
                    author_avatar: avatar.as_deref(),
                    content,
                    status: status.db_value(),
                    moderation_reason: reason.as_deref(),
                    created_at: iso_date(at),
                    page: page.map(|(title, slug)| ListedComment { title, slug }),
                }
            },
        )
        .collect();
    Ok(Json(CommentsAnswer { comments }).into_response())
}

#[derive(Deserialize)]
pub struct CommentInPath {
    comment_id: String,
}

/// `DELETE /comments/{comment_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(CommentInPath { comment_id }): Path<CommentInPath>,
) -> Result<Response, Failure> {
    if !member.moderate_comments {
        return Err(forbidden());
    }
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    Entity::delete_many()
        .filter(Column::Id.eq(comment_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
