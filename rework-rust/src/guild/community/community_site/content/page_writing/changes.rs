//! `PATCH /pages/{page_id}`: changes what was sent of a page, its draft included. What the
//! public reads of its content waits for the next publication.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    sea_orm::ActiveValue::Unchanged,
};

use crate::{
    SiteMember,
    audience::public_copy,
    content::{
        pages::{EditedPage, PageInPath, editable_page},
        sent_fields::{distinct, invalid_field, optional_text},
    },
    document::{addresses, normalized, sections::sectionized},
    is_row_id, refused,
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{IsoDate, is_discord_id},
    sent_values::{cut_text, length},
};
use entities_websites::site_page::{ActiveModel, Column, Entity, SitePageKind, SiteVisibility};

const LONGEST_TITLE: usize = 140;
const LONGEST_SLUG: usize = 80;
const LONGEST_EXCERPT: usize = 400;
const LONGEST_ICON: usize = 16;
const LONGEST_SEO_TITLE: usize = 70;
const LONGEST_SEO_DESCRIPTION: usize = 200;
const LONGEST_TAG: usize = 30;
const MOST_TAGS: usize = 10;
const MOST_ROLES: usize = 25;
/// The addresses the site keeps for itself (`site/paths.ts`).
const RESERVED: [&str; 21] = [
    "_",
    "wiki",
    "blog",
    "search",
    "me",
    "profile",
    "embed",
    "login",
    "logout",
    "rss.xml",
    "sitemap.xml",
    "robots.txt",
    "feed",
    "api",
    "u",
    "votes",
    "form",
    "preview",
    "shop",
    "boutique",
    "forum",
];

#[derive(Serialize)]
struct Answer {
    page: SavedPage,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedPage {
    id: String,
    slug: String,
    title: String,
    updated_at: IsoDate,
    has_unpublished_changes: bool,
}

pub async fn save(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(PageInPath { page_id }): Path<PageInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let (site, page) = editable_page(db, &member, &page_id).await?;

    let slug = new_slug(&sent, &page)?;
    let parent = new_parent(&sent, &page);
    let mut changes = changes_in(&sent)?;
    if let Some(slug) = &slug {
        check_slug_is_free(db, &site.id, &page, slug).await?;
    }
    if let Some(Some(parent_id)) = &parent {
        check_parent(db, &site.id, &page_id, parent_id).await?;
    }

    // The menu and the lists of the public show these at once.
    let is_seen_now = slug.is_some() || parent.is_some() || changes.visibility.is_set();
    changes.id = Unchanged(page_id);
    changes.last_edited_by_id = Set(Some(member.user_id));
    changes.slug = slug.map_or(NotSet, Set);
    changes.parent_id = parent.map_or(NotSet, Set);
    let saved = changes.update(db).await?;
    if is_seen_now {
        public_copy::forget(&engine, &member.guild_id).await;
    }

    let page = SavedPage {
        id: saved.id,
        slug: saved.slug,
        title: saved.title,
        updated_at: IsoDate(saved.updated_at),
        has_unpublished_changes: saved.has_unpublished_changes,
    };
    Ok(Json(Answer { page }).into_response())
}

/// What was sent that needs nothing else to be checked.
fn changes_in(sent: &Value) -> Result<ActiveModel, Failure> {
    let mut changes = <ActiveModel as Default>::default();
    if let Some(title) = sent.get("title") {
        let title = cut_text(title.as_str().unwrap_or_default().trim(), LONGEST_TITLE);
        if title.is_empty() {
            return Err(refused(StatusCode::BAD_REQUEST, "title_required"));
        }
        changes.title = Set(title.to_string());
        changes.has_unpublished_changes = Set(true);
    }
    let text = |name: &str, longest: usize| -> Result<_, Failure> {
        let text = sent.get(name).map(|sent| optional_text(sent, longest));
        Ok(text.transpose()?.map_or(NotSet, Set))
    };
    changes.excerpt = text("excerpt", LONGEST_EXCERPT)?;
    changes.icon = text("icon", LONGEST_ICON)?;
    changes.seo_title = text("seoTitle", LONGEST_SEO_TITLE)?;
    changes.seo_description = text("seoDescription", LONGEST_SEO_DESCRIPTION)?;
    if let Some(cover) = sent.get("coverUrl") {
        changes.cover_url = Set(cover_in(cover)?);
    }
    if let Some(tags) = sent.get("tags") {
        let kept = |tag: &str| {
            let tag = cut_text(tag.trim(), LONGEST_TAG);
            (!tag.is_empty()).then(|| tag.to_string())
        };
        changes.tags = Set(Some(distinct(tags, MOST_TAGS, kept)?));
    }
    if let Some(visibility) = sent.get("visibility") {
        changes.visibility = Set(visibility_in(visibility).ok_or_else(invalid_field)?);
    }
    if let Some(roles) = sent.get("visibleRoleIds") {
        let kept = |role: &str| is_discord_id(role).then(|| role.to_string());
        changes.visible_role_ids = Set(Some(distinct(roles, MOST_ROLES, kept)?));
    }
    if let Some(enabled) = sent.get("commentsEnabled") {
        changes.comments_enabled = Set(*enabled == true);
    }
    if let Some(draft) = sent.get("draftContent") {
        changes.draft_content = Set(sectionized(&normalized(draft)));
        changes.has_unpublished_changes = Set(true);
        // What the shared editing kept isn't this draft any more: it starts from it.
        changes.collab_state = Set(None);
    }
    Ok(changes)
}

fn cover_in(sent: &Value) -> Result<Option<String>, Failure> {
    if sent.is_null() || *sent == "" {
        return Ok(None);
    }
    let image = addresses::image(sent);
    let image = image.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "invalid_image"))?;
    Ok(Some(image))
}

fn visibility_in(sent: &Value) -> Option<SiteVisibility> {
    Some(match sent.as_str()? {
        "PUBLIC" => SiteVisibility::Public,
        "MEMBERS" => SiteVisibility::Members,
        "ROLES" => SiteVisibility::Roles,
        "STAFF" => SiteVisibility::Staff,
        _ => return None,
    })
}

/// The address asked for, when it isn't the one the page has.
fn new_slug(sent: &Value, page: &EditedPage) -> Result<Option<String>, Failure> {
    let Some(slug) = sent.get("slug") else {
        return Ok(None);
    };
    let slug = slug.as_str().ok_or_else(invalid_field)?;
    let slug = slug.trim().to_lowercase();
    if slug == page.slug {
        return Ok(None);
    }
    let is_word = |word: &str| {
        !word.is_empty()
            && word
                .bytes()
                .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())
    };
    let why = if slug.is_empty() {
        "slug_too_short"
    } else if length(&slug) > LONGEST_SLUG {
        "slug_too_long"
    } else if !slug.split('-').all(is_word) {
        "slug_invalid"
    } else if RESERVED.contains(&slug.as_str()) {
        "slug_reserved"
    } else {
        return Ok(Some(slug));
    };
    Err(refused(StatusCode::BAD_REQUEST, why))
}

async fn check_slug_is_free(
    db: &ADb,
    site_id: &str,
    page: &EditedPage,
    slug: &str,
) -> Result<(), Failure> {
    let taken = search!(Entity => SiteId eq site_id, Kind eq page.kind.clone(), Slug eq slug)
        .count(db)
        .await?;
    if taken > 0 {
        return Err(refused(StatusCode::CONFLICT, "slug_taken"));
    }
    Ok(())
}

/// Where the page goes in the tree of the wiki, the only kind that has one: under another,
/// or at the root for what isn't the id of a page.
fn new_parent(sent: &Value, page: &EditedPage) -> Option<Option<String>> {
    let parent = sent.get("parentId")?;
    if page.kind != SitePageKind::Wiki {
        return None;
    }
    let parent = parent.as_str().filter(|parent| is_row_id(parent));
    Some(parent.map(str::to_string))
}

/// Refuses a page of another site, and one that is under `page_id`.
async fn check_parent(
    db: &ADb,
    site_id: &str,
    page_id: &str,
    parent_id: &str,
) -> Result<(), Failure> {
    let tree: Vec<(String, Option<String>)> =
        search!(Entity => SiteId eq site_id, Kind eq SitePageKind::Wiki)
            .into_select()
            .select_only()
            .columns([Column::Id, Column::ParentId])
            .into_tuple()
            .all(db)
            .await?;
    let tree: HashMap<&str, Option<&str>> = tree
        .iter()
        .map(|(id, parent)| (id.as_str(), parent.as_deref()))
        .collect();
    if !tree.contains_key(parent_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "invalid_parent"));
    }
    let above = std::iter::successors(Some(parent_id), |id| tree.get(id).copied().flatten());
    // No branch is longer than the tree has pages.
    if above.take(tree.len()).any(|id| id == page_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "parent_cycle"));
    }
    Ok(())
}
