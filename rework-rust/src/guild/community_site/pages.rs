//! `/pages/{page_id}`: a page as its editor opens it, and the versions
//! published before.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, sea_orm::DerivePartialModel, utils::aliases::ADb};

use super::{SiteMember, forbidden, is_row_id, refused};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_websites::{
    community_site as site, site_page as page, site_page::SitePageKind,
    site_page_revision as revision,
};
use guild_core::network::data_server;

/// The versions the history of a page shows.
const MOST_REVISIONS: u64 = 100;

#[derive(Deserialize)]
pub struct PageInPath {
    pub(crate) page_id: String,
}

#[derive(Deserialize)]
pub struct RevisionInPath {
    pub(crate) page_id: String,
    pub(crate) revision_id: String,
}

fn page_missing() -> Failure {
    refused(StatusCode::NOT_FOUND, "page_missing")
}

/// The server's site, with the search of its page `page_id`.
fn page_of_site<'a>(
    member: &'a SiteMember,
    page_id: &str,
) -> Result<(&'a site::Model, Select<page::Entity>), Failure> {
    let Some(site) = member.site.as_ref().filter(|_| is_row_id(page_id)) else {
        return Err(page_missing());
    };
    let page = search!(page::Entity => Id eq page_id, SiteId eq site.id.as_str()).into_select();
    Ok((site, page))
}

/// What a write needs to know of a page, without its content.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "page::Entity")]
pub(crate) struct EditedPage {
    pub kind: SitePageKind,
    pub slug: String,
    pub parent_id: Option<String>,
}

/// The page `page_id` the member may write, and its site.
pub(crate) async fn editable_page<'a>(
    db: &ADb,
    member: &'a SiteMember,
    page_id: &str,
) -> Result<(&'a site::Model, EditedPage), Failure> {
    let (site, page) = page_of_site(member, page_id)?;
    let page = page.into_partial_model::<EditedPage>().one(db).await?;
    let page = page.ok_or_else(page_missing)?;
    if member.can_edit(&page.kind) {
        Ok((site, page))
    } else {
        Err(forbidden())
    }
}

/// A version of a page of the site, with its content.
pub(crate) async fn kept_revision(
    db: &ADb,
    site: &site::Model,
    page_id: &str,
    revision_id: &str,
) -> Result<revision::Model, Failure> {
    // The versions are stored under the server whose data this one uses.
    let data_id = data_server(db, &site.guild_id).await;
    let kept = search!(
        revision::Entity => Id eq revision_id, PageId eq page_id, GuildId eq data_id
    )
    .first(db)
    .await?;
    kept.ok_or_else(|| refused(StatusCode::NOT_FOUND, "revision_missing"))
}

#[derive(Serialize)]
pub struct PageAnswer<'a> {
    pub page: ShownPage<'a>,
}

/// `GET /pages/{page_id}`: the draft and the settings of a page.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(PageInPath { page_id }): Path<PageInPath>,
) -> Result<Response, Failure> {
    let (_, page) = page_of_site(&member, &page_id)?;
    let found = page.one(&engine.db).await?.ok_or_else(page_missing)?;
    if !member.can_edit(&found.kind) {
        return Err(forbidden());
    }
    Ok(Json(PageAnswer {
        page: page_as_json(&found),
    })
    .into_response())
}

#[derive(Serialize)]
pub struct RevisionsAnswer<'a> {
    pub revisions: Vec<ListedRevision<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedRevision<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub author_id: &'a str,
    pub note: Option<&'a str>,
    pub created_at: String,
}

/// `GET /pages/{page_id}/revisions`: the latest versions published, without
/// their content.
pub async fn read_revisions(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(PageInPath { page_id }): Path<PageInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let (site, _) = editable_page(db, &member, &page_id).await?;
    // The versions are stored under the server whose data this one uses.
    let data_id = data_server(db, &site.guild_id).await;

    let revisions: Vec<(String, String, String, Option<String>, NaiveDateTime)> =
        search!(revision::Entity =>
            PageId eq page_id.as_str(), GuildId eq data_id, desc CreatedAt)
        .into_select()
        .select_only()
        .columns([
            revision::Column::Id,
            revision::Column::Title,
            revision::Column::AuthorId,
            revision::Column::Note,
            revision::Column::CreatedAt,
        ])
        .limit(MOST_REVISIONS)
        .into_tuple()
        .all(db)
        .await?;
    let revisions: Vec<_> = revisions
        .iter()
        .map(|(id, title, author_id, note, created_at)| ListedRevision {
            id,
            title,
            author_id,
            note: note.as_deref(),
            created_at: iso_date(created_at),
        })
        .collect();
    Ok(Json(RevisionsAnswer { revisions }).into_response())
}

#[derive(Serialize)]
pub struct RevisionAnswer<'a> {
    pub revision: ShownRevision<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRevision<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub content: &'a Value,
    pub created_at: String,
    pub author_id: &'a str,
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
    let (site, _) = editable_page(db, &member, &page_id).await?;
    let kept = kept_revision(db, site, &page_id, &revision_id).await?;
    let revision = ShownRevision {
        id: &kept.id,
        title: &kept.title,
        content: &kept.content,
        created_at: iso_date(&kept.created_at),
        author_id: &kept.author_id,
    };
    Ok(Json(RevisionAnswer { revision }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPage<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub slug: &'a str,
    pub title: &'a str,
    pub parent_id: Option<&'a str>,
    pub sort_order: i32,
    pub tags: &'a [String],
    pub visibility: &'a str,
    pub published_at: Option<String>,
    pub first_published_at: Option<String>,
    pub scheduled_at: Option<String>,
    pub has_unpublished_changes: bool,
    pub archived_at: Option<String>,
    pub author_id: &'a str,
    pub last_edited_by_id: Option<&'a str>,
    pub updated_at: String,
    pub excerpt: Option<&'a str>,
    pub cover_url: Option<&'a str>,
    pub icon: Option<&'a str>,
    pub visible_role_ids: &'a [String],
    pub draft_content: &'a Value,
    pub published_title: Option<&'a str>,
    pub comments_enabled: bool,
    pub seo_title: Option<&'a str>,
    pub seo_description: Option<&'a str>,
}

/// A page as its editor needs it: neither the published content nor what
/// the shared editing keeps of it.
fn page_as_json(page: &page::Model) -> ShownPage<'_> {
    ShownPage {
        id: &page.id,
        kind: page.kind.db_value(),
        slug: &page.slug,
        title: &page.title,
        parent_id: page.parent_id.as_deref(),
        sort_order: page.sort_order,
        tags: page.tags.as_deref().unwrap_or_default(),
        visibility: page.visibility.db_value(),
        published_at: page.published_at.as_ref().map(iso_date),
        first_published_at: page.first_published_at.as_ref().map(iso_date),
        scheduled_at: page.scheduled_at.as_ref().map(iso_date),
        has_unpublished_changes: page.has_unpublished_changes,
        archived_at: page.archived_at.as_ref().map(iso_date),
        author_id: &page.author_id,
        last_edited_by_id: page.last_edited_by_id.as_deref(),
        updated_at: iso_date(&page.updated_at),
        excerpt: page.excerpt.as_deref(),
        cover_url: page.cover_url.as_deref(),
        icon: page.icon.as_deref(),
        visible_role_ids: page.visible_role_ids.as_deref().unwrap_or_default(),
        draft_content: &page.draft_content,
        published_title: page.published_title.as_deref(),
        comments_enabled: page.comments_enabled,
        seo_title: page.seo_title.as_deref(),
        seo_description: page.seo_description.as_deref(),
    }
}
