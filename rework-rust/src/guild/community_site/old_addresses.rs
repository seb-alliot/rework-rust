//! `GET /api/site/redirect`: where the site of a server shows what one of the
//! dashboard's older public pages did (an appeal, a form, a ranking…). `path`
//! is `null` when the older page must stay: no site to open, none of its
//! public pages shows it, or the server turned the redirection off.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use base::{
    cache::shared_with_bot::{keep, kept},
    common::{web::response::Failure, writing::format::is_discord_id},
};
use entities_questionnaires::custom_form as form;
use entities_servers::guild;
use entities_websites::{
    community_site as site, site_page as page,
    site_page::{SitePageKind, SiteVisibility},
};
use guild_core::features;

const SITE: &str = "site";
const SECONDS_KEPT: u64 = 300;
const MOST_PAGES: u64 = 500;
const KEPT: [(&str, &str); 1] = [("cache-control", "public, max-age=60")];

/// The block that shows the same thing, and which of its variants.
struct Block {
    module: &'static str,
    variant: Option<&'static str>,
}

/// The block that replaces an older page.
fn block_of(kind: &str) -> Option<Block> {
    let (module, variant) = match kind {
        "appeal" => ("appeal", None),
        "news" => ("news", None),
        "leaderboard-xp" => ("leaderboard", Some("xp")),
        "leaderboard-prestige" => ("leaderboard", Some("prestige")),
        "clans" => ("clans", Some("leveling")),
        "clans-rpg" => ("clans", Some("rpg")),
        "giveaways" => ("giveaways", None),
        _ => return None,
    };
    Some(Block { module, variant })
}

impl Block {
    /// Whether a page holds the block, at any depth.
    fn is_in(&self, node: &Value) -> bool {
        let is_this = node["type"] == "module" && node["attrs"]["module"] == self.module;
        let is_variant = || {
            let usual = if self.module == "clans" {
                "leveling"
            } else {
                "xp"
            };
            self.variant
                .is_none_or(|variant| match &node["attrs"]["config"]["variant"] {
                    Value::Null => usual == variant,
                    chosen => chosen == variant,
                })
        };
        is_this && is_variant()
            || node["content"]
                .as_array()
                .is_some_and(|nodes| nodes.iter().any(|node| self.is_in(node)))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    #[serde(default)]
    form_id: String,
    #[serde(default)]
    guild_id: String,
    #[serde(default)]
    kind: String,
}

/// `GET /api/site/redirect?formId=` or `?guildId=&kind=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let path = if !asked.form_id.is_empty() {
        path_of_form(&engine.db, &asked.form_id).await?
    } else if is_discord_id(&asked.guild_id)
        && let Some(block) = block_of(&asked.kind)
    {
        path_of_block(&engine, &asked.guild_id, &asked.kind, &block).await?
    } else {
        None
    };
    Ok((KEPT, Json(json!({ "path": path }))).into_response())
}

/// The site older pages lead to: published, not suspended, its module on and
/// the redirection left on.
async fn site_of(db: &ADb, guild_id: &str) -> Result<Option<site::Model>, DbErr> {
    let found = site::Entity::find()
        .filter(site::Column::GuildId.eq(guild_id))
        .filter(site::Column::Published.eq(true))
        .filter(site::Column::SuspendedAt.is_null())
        .one(db)
        .await?;
    let Some(found) = found.filter(|site| site.settings["legacyRedirect"] != false) else {
        return Ok(None);
    };
    let server = guild::Entity::find_by_id(guild_id.to_string())
        .one(db)
        .await?;
    let Some(server) = server else {
        return Ok(None);
    };
    let (_, running) = features::of_server(db, &server).await?;
    Ok((running.get(SITE) == Some(&true)).then_some(found))
}

async fn path_of_form(db: &ADb, form_id: &str) -> Result<Option<String>, DbErr> {
    let has_shape = (20..=32).contains(&form_id.len())
        && form_id.bytes().all(|byte| byte.is_ascii_alphanumeric());
    if !has_shape {
        return Ok(None);
    }
    let guild_id: Option<String> = form::Entity::find_by_id(form_id)
        .select_only()
        .column(form::Column::GuildId)
        .filter(form::Column::IsActive.eq(true))
        .into_tuple()
        .one(db)
        .await?;
    let Some(guild_id) = guild_id else {
        return Ok(None);
    };
    let site = site_of(db, &guild_id).await?;
    Ok(site.map(|site| format!("/s/{}/form/{form_id}", site.slug)))
}

async fn path_of_block(
    engine: &AEngine,
    guild_id: &str,
    kind: &str,
    block: &Block,
) -> Result<Option<String>, DbErr> {
    let Some(site) = site_of(&engine.db, guild_id).await? else {
        return Ok(None);
    };
    // An empty path is kept too: no page shows the block.
    let key = format!("guild:{guild_id}:site-redirect:{kind}");
    if let Some(Value::String(path)) = kept(engine, &key).await {
        return Ok(Some(path).filter(|path| !path.is_empty()));
    }
    let path = page_with(&engine.db, &site, block).await?;
    let to_keep = Value::from(path.as_deref().unwrap_or_default());
    keep(engine, &key, &to_keep, SECONDS_KEPT).await;
    Ok(path)
}

/// The first public page holding the block, the home page before the others.
async fn page_with(db: &ADb, site: &site::Model, block: &Block) -> Result<Option<String>, DbErr> {
    let mut pages: Vec<(String, SitePageKind, String, Option<Value>)> = page::Entity::find()
        .select_only()
        .columns([
            page::Column::Id,
            page::Column::Kind,
            page::Column::Slug,
            page::Column::PublishedContent,
        ])
        .filter(page::Column::SiteId.eq(site.id.as_str()))
        .filter(page::Column::PublishedAt.is_not_null())
        .filter(page::Column::ArchivedAt.is_null())
        .filter(page::Column::Visibility.eq(SiteVisibility::Public))
        .filter(page::Column::Kind.is_in([SitePageKind::Page, SitePageKind::Wiki]))
        .order_by_asc(page::Column::Kind)
        .order_by_asc(page::Column::SortOrder)
        .limit(MOST_PAGES)
        .into_tuple()
        .all(db)
        .await?;
    let home = site.home_page_id.as_deref();
    pages.sort_by_key(|(id, ..)| Some(id.as_str()) != home);

    let base = format!("/s/{}", site.slug);
    let found = pages
        .into_iter()
        .find(|(.., content)| content.as_ref().is_some_and(|page| block.is_in(page)));
    Ok(found.map(|(id, kind, slug, _)| {
        if Some(id.as_str()) == home {
            base
        } else if matches!(kind, SitePageKind::Wiki) {
            format!("{base}/wiki/{slug}")
        } else {
            format!("{base}/{slug}")
        }
    }))
}
