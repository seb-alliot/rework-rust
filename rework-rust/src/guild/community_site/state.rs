//! `GET /api/site-admin/{guild_id}`: the site of a server with the list of
//! its pages, what the member may do there, and what a new site starts from.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{
    hmac::{Hmac, KeyInit, Mac},
    prelude::*,
    utils::aliases::ADb,
};
use sea_orm::DerivePartialModel;
use unicode_normalization::UnicodeNormalization;

use super::SiteMember;
use crate::{
    common::{
        format::{base36, iso_date},
        response::Failure,
        whole_row::whole_row,
    },
    discord::{
        identities::{banner_of, icon_of},
        server,
    },
    entities::{
        community_site as site, guild,
        site_page::{self as page, SitePageKind, SiteVisibility},
        site_slug_redirect as redirect,
    },
    guild::features,
    settings::SETTINGS,
};

/// The kinds of community a site can start from (`siteTemplates.ts`).
const TEMPLATES: [&str; 6] = ["general", "gaming", "rp", "esport", "etude", "dev"];
/// The addresses that would pass for Kotbo itself (`site/paths.ts`).
const RESERVED: [&str; 15] = [
    "kotbo",
    "admin",
    "api",
    "www",
    "dashboard",
    "support",
    "help",
    "aide",
    "login",
    "sitemap.xml",
    "robots.txt",
    "static",
    "assets",
    "discord",
    "staff-kotbo",
];
const MOST_PAGES: u64 = 6000;
const PREVIEWED_FOR: TimeDelta = TimeDelta::days(7);
/// The size of the server's pictures, in pixels.
const ICON: u16 = 128;
const BANNER: u16 = 1024;

const LONGEST_SLUG: usize = 40;
/// Leaves room for the number added to an address already taken.
const LONGEST_SEED: usize = 34;
const SHORTEST_SLUG: usize = 3;
const SLUGS_TRIED: usize = 50;

/// A page in the list, without its content.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "page::Entity")]
struct Listed {
    id: String,
    kind: SitePageKind,
    slug: String,
    title: String,
    parent_id: Option<String>,
    sort_order: i32,
    tags: Option<Vec<String>>,
    visibility: SiteVisibility,
    published_at: Option<NaiveDateTime>,
    first_published_at: Option<NaiveDateTime>,
    scheduled_at: Option<NaiveDateTime>,
    has_unpublished_changes: bool,
    archived_at: Option<NaiveDateTime>,
    author_id: String,
    last_edited_by_id: Option<String>,
    updated_at: NaiveDateTime,
}

impl Listed {
    fn shown(&self) -> Value {
        json!({
            "id": self.id,
            "kind": self.kind.db_value(),
            "slug": self.slug,
            "title": self.title,
            "parentId": self.parent_id,
            "sortOrder": self.sort_order,
            "tags": self.tags.as_deref().unwrap_or_default(),
            "visibility": self.visibility.db_value(),
            "publishedAt": self.published_at.as_ref().map(iso_date),
            "firstPublishedAt": self.first_published_at.as_ref().map(iso_date),
            "scheduledAt": self.scheduled_at.as_ref().map(iso_date),
            "hasUnpublishedChanges": self.has_unpublished_changes,
            "archivedAt": self.archived_at.as_ref().map(iso_date),
            "authorId": self.author_id,
            "lastEditedById": self.last_edited_by_id,
            "updatedAt": iso_date(&self.updated_at),
        })
    }
}

/// The pages of the kinds the member may write.
async fn pages(db: &ADb, member: &SiteMember) -> Result<Vec<Value>, DbErr> {
    let Some(site) = &member.site else {
        return Ok(Vec::new());
    };
    let kinds = [SitePageKind::Page, SitePageKind::Wiki, SitePageKind::Blog];
    let kinds = kinds.into_iter().filter(|kind| member.can_edit(kind));
    let pages = page::Entity::find()
        .filter(page::Column::SiteId.eq(site.id.as_str()))
        .filter(page::Column::Kind.is_in(kinds))
        .order_by_asc(page::Column::Kind)
        .order_by_asc(page::Column::SortOrder)
        .order_by_asc(page::Column::CreatedAt)
        .limit(MOST_PAGES)
        .into_partial_model::<Listed>()
        .all(db)
        .await?;
    Ok(pages.iter().map(Listed::shown).collect())
}

/// Which of the modules of the site run on the server: all of them for one
/// the database doesn't know.
async fn modules(db: &ADb, guild_id: &str) -> Result<Value, DbErr> {
    let server = guild::Entity::find_by_id(guild_id.to_string())
        .one(db)
        .await?;
    let running = match &server {
        Some(server) => features::of_server(db, server).await?.1,
        None => Default::default(),
    };
    let runs = |key: &str| running.get(key) != Some(&false);
    Ok(json!({
        "site": runs("site"),
        "site_wiki": runs("site_wiki"),
        "site_blog": runs("site_blog"),
    }))
}

/// What opens the whole site before it is online, for a week: the site, the
/// end in base 36, then a signature only Kotbo can write. `None` without the
/// secret that signs it.
fn preview_token(site_id: &str) -> Option<String> {
    if SETTINGS.jwt_secret.is_empty() {
        return None;
    }
    let end = (Utc::now() + PREVIEWED_FOR).timestamp_millis();
    let named = format!("site.{site_id}.{}", base36(end.unsigned_abs()));
    let secret = format!("site-preview-all:{}", SETTINGS.jwt_secret);
    let mut signed =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    signed.update(named.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(signed.finalize().into_bytes());
    Some(format!("{named}.{signature}"))
}

/// `name` as an address: lower case, no accents, dashes between the words.
fn slug_of(name: &str) -> String {
    let mut slug = String::new();
    let letters = name
        .nfd()
        .filter(|letter| !('\u{300}'..='\u{36f}').contains(letter));
    for letter in letters.flat_map(char::to_lowercase) {
        if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
            slug.push(letter);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.truncate(LONGEST_SEED);
    slug.trim_end_matches('-').to_string()
}

/// A free address for the site of a server called `name`.
async fn free_slug(db: &ADb, name: &str) -> Result<String, DbErr> {
    let mut seed = slug_of(name);
    if seed.is_empty() {
        seed = "communaute".to_string();
    }
    // Digits alone would pass for an identifier of Discord.
    if seed.len() < SHORTEST_SLUG || seed.bytes().all(|byte| byte.is_ascii_digit()) {
        seed = format!("serveur-{seed}");
        seed.truncate(LONGEST_SEED);
    }
    let tried: Vec<String> = (1..=SLUGS_TRIED)
        .map(|number| match number {
            1 => seed.clone(),
            _ => format!("{seed}-{number}"),
        })
        .filter(|slug| !RESERVED.contains(&slug.as_str()))
        .collect();

    let slugs = || tried.iter().map(String::as_str);
    let used = site::Entity::find()
        .select_only()
        .column(site::Column::Slug)
        .filter(site::Column::Slug.is_in(slugs()))
        .into_tuple::<String>()
        .all(db);
    // An address a site had before still leads to it.
    let left = redirect::Entity::find()
        .select_only()
        .column(redirect::Column::Slug)
        .filter(redirect::Column::Slug.is_in(slugs()))
        .into_tuple::<String>()
        .all(db);
    let (used, left) = tokio::try_join!(used, left)?;

    let free = tried
        .iter()
        .find(|slug| !used.contains(slug) && !left.contains(slug));
    Ok(free.cloned().unwrap_or_else(|| {
        let now = base36(Utc::now().timestamp_millis().unsigned_abs());
        let mut slug = format!("{seed}-{now}");
        slug.truncate(LONGEST_SLUG);
        slug
    }))
}

/// `GET /api/site-admin/{guild_id}`. Someone who only writes the wiki or the
/// blog reads no setting of the site.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let (pages, modules, known) = tokio::join!(
        pages(db, &member),
        modules(db, guild_id),
        server::server(guild_id),
    );
    let (pages, modules) = (pages?, modules?);
    let known = known.ok();
    let known = known.as_deref().and_then(Option::as_ref);

    let base_url = format!("{}/s/", SETTINGS.dashboard_url);
    let site = member.site.as_ref();
    let shown = site.map(|site| {
        if member.manage || member.dashboard {
            whole_row(site)
        } else {
            json!({
                "id": site.id,
                "slug": site.slug,
                "published": site.published,
                "theme": site.theme,
            })
        }
    });
    let preview_url = site
        .filter(|site| !site.published && member.manage)
        .and_then(|site| {
            let token = preview_token(&site.id)?;
            Some(format!("{base_url}{}?apercu={token}", site.slug))
        });
    let suggested = match site {
        Some(_) => None,
        None => Some(free_slug(db, known.map_or(guild_id, |known| &known.name)).await?),
    };
    let discord = known.map(|known| {
        json!({
            "name": known.name,
            "iconUrl": icon_of(known, ICON),
            "bannerUrl": banner_of(known, BANNER),
        })
    });
    Ok(Json(json!({
        "site": shown,
        "previewUrl": preview_url,
        "pages": pages,
        "rights": {
            "manage": member.manage,
            "wiki": member.wiki,
            "blog": member.blog,
            "moderateComments": member.moderate_comments,
            "viewStats": member.view_stats,
        },
        "modules": modules,
        "baseUrl": base_url,
        "suggestedSlug": suggested,
        "templates": TEMPLATES,
        "guild": discord,
    }))
    .into_response())
}
