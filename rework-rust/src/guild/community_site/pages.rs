//! `/pages/{page_id}`: a page as its editor opens it, and the versions
//! published before.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{SiteMember, forbidden, is_row_id, refused};
use crate::{
    common::{format::iso_date, response::Failure},
    entities::{
        community_site as site,
        site_page::{self as page},
        site_page_revision as revision,
    },
    guild::network::data_server,
};

/// The versions the history of a page shows.
const MOST_REVISIONS: u64 = 100;

#[derive(Deserialize)]
pub struct PageInPath {
    page_id: String,
}

#[derive(Deserialize)]
pub struct RevisionInPath {
    page_id: String,
    revision_id: String,
}

fn page_missing() -> Failure {
    refused(StatusCode::NOT_FOUND, "page_missing")
}

/// The page of the server's site the member may write, with that site.
async fn editable<'a>(
    db: &ADb,
    member: &'a SiteMember,
    page_id: &str,
) -> Result<(&'a site::Model, page::Model), Failure> {
    let Some(site) = member.site.as_ref().filter(|_| is_row_id(page_id)) else {
        return Err(page_missing());
    };
    let found = page::Entity::find()
        .filter(page::Column::Id.eq(page_id))
        .filter(page::Column::SiteId.eq(site.id.as_str()))
        .one(db)
        .await?;
    let Some(found) = found else {
        return Err(page_missing());
    };
    if member.can_edit(&found.kind) {
        Ok((site, found))
    } else {
        Err(forbidden())
    }
}

/// `GET /pages/{page_id}`: the draft and the settings of a page.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(PageInPath { page_id }): Path<PageInPath>,
) -> Result<Response, Failure> {
    let (_, found) = editable(&engine.db, &member, &page_id).await?;
    Ok(Json(json!({ "page": shown(&found) })).into_response())
}

/// `GET /pages/{page_id}/revisions`: the latest versions published, without
/// their content.
pub async fn read_revisions(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(PageInPath { page_id }): Path<PageInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let (site, found) = editable(db, &member, &page_id).await?;
    // The versions are stored under the server whose data this one uses.
    let data_id = data_server(db, &site.guild_id).await;

    let revisions: Vec<(String, String, String, Option<String>, NaiveDateTime)> =
        revision::Entity::find()
            .select_only()
            .columns([
                revision::Column::Id,
                revision::Column::Title,
                revision::Column::AuthorId,
                revision::Column::Note,
                revision::Column::CreatedAt,
            ])
            .filter(revision::Column::PageId.eq(found.id.as_str()))
            .filter(revision::Column::GuildId.eq(data_id))
            .order_by_desc(revision::Column::CreatedAt)
            .limit(MOST_REVISIONS)
            .into_tuple()
            .all(db)
            .await?;
    let revisions: Vec<Value> = revisions
        .iter()
        .map(|(id, title, author_id, note, created_at)| {
            json!({
                "id": id,
                "title": title,
                "authorId": author_id,
                "note": note,
                "createdAt": iso_date(created_at),
            })
        })
        .collect();
    Ok(Json(json!({ "revisions": revisions })).into_response())
}

/// `GET /pages/{page_id}/revisions/{revision_id}`: one version, with its
/// content.
pub async fn read_revision(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(RevisionInPath {
        page_id,
        revision_id,
    }): Path<RevisionInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let (site, found) = editable(db, &member, &page_id).await?;
    let data_id = data_server(db, &site.guild_id).await;

    let kept = revision::Entity::find()
        .filter(revision::Column::Id.eq(revision_id))
        .filter(revision::Column::PageId.eq(found.id.as_str()))
        .filter(revision::Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    let Some(kept) = kept else {
        return Err(refused(StatusCode::NOT_FOUND, "revision_missing"));
    };
    let revision = json!({
        "id": kept.id,
        "title": kept.title,
        "content": kept.content,
        "createdAt": iso_date(&kept.created_at),
        "authorId": kept.author_id,
    });
    Ok(Json(json!({ "revision": revision })).into_response())
}

/// A page as its editor needs it: neither the published content nor what
/// the shared editing keeps of it.
fn shown(page: &page::Model) -> Value {
    json!({
        "id": page.id,
        "kind": page.kind.db_value(),
        "slug": page.slug,
        "title": page.title,
        "parentId": page.parent_id,
        "sortOrder": page.sort_order,
        "tags": page.tags.as_deref().unwrap_or_default(),
        "visibility": page.visibility.db_value(),
        "publishedAt": page.published_at.as_ref().map(iso_date),
        "firstPublishedAt": page.first_published_at.as_ref().map(iso_date),
        "scheduledAt": page.scheduled_at.as_ref().map(iso_date),
        "hasUnpublishedChanges": page.has_unpublished_changes,
        "archivedAt": page.archived_at.as_ref().map(iso_date),
        "authorId": page.author_id,
        "lastEditedById": page.last_edited_by_id,
        "updatedAt": iso_date(&page.updated_at),
        "excerpt": page.excerpt,
        "coverUrl": page.cover_url,
        "icon": page.icon,
        "visibleRoleIds": page.visible_role_ids.as_deref().unwrap_or_default(),
        "draftContent": page.draft_content,
        "publishedTitle": page.published_title,
        "commentsEnabled": page.comments_enabled,
        "seoTitle": page.seo_title,
        "seoDescription": page.seo_description,
    })
}
