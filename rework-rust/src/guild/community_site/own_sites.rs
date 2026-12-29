//! `GET /api/site-editor/mine`: the sites whose wiki or blog the member writes
//! by one of their roles, on servers whose dashboard they often can't open.
use runique::{prelude::*, utils::aliases::ADb};

use super::state::{self, ShownPageOfState};
use base_auth::{session::Session, signed_in::SignedIn};
use base_discord::server_content::server;
use base_discord_people::identities::server_icon;
use base_settings::SETTINGS;
use base_web::response::Failure;
use entities_websites::{community_site as site, site_page::SitePageKind};
use guild_core::user::guilds::{self, Guild};

const MOST_SITES: u64 = 500;
const ICON: u16 = 64;

#[derive(Serialize)]
struct SitesAnswer {
    sites: Vec<WrittenSite>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WrittenSite {
    guild_id: String,
    guild_name: String,
    guild_icon: Option<String>,
    site: ShownSite,
    kinds: Vec<&'static str>,
    pages: Vec<ShownPageOfState>,
}

#[derive(Serialize)]
struct ShownSite {
    slug: String,
    name: Option<String>,
    url: String,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let present = guilds::of_bot().await?;
    let joined = servers_of(&session).await;
    let shared: HashMap<&str, &Guild> = present
        .iter()
        .filter(|guild| joined.as_ref().is_none_or(|ids| ids.contains(&guild.id)))
        .map(|guild| (guild.id.as_str(), guild))
        .collect();
    let mut sites = Vec::new();
    for site in with_writers(db, shared.keys().copied()).await? {
        if let Some(guild) = shared.get(site.guild_id.as_str())
            && let Some(written) = written_by(db, &session.user_id, guild, site).await?
        {
            sites.push(written);
        }
    }
    Ok(Json(SitesAnswer { sites }).into_response())
}

/// The servers of the member; `None` when Discord doesn't give them: each one
/// is then asked for the member.
async fn servers_of(session: &Session) -> Option<HashSet<String>> {
    let token = session.access_token()?;
    let joined = guilds::of_member(&session.user_id, &token, false)
        .await
        .ok()?;
    Some(joined.iter().map(|guild| guild.id.clone()).collect())
}

/// The sites of `guild_ids` that name writers' roles.
async fn with_writers(
    db: &ADb,
    guild_ids: impl Iterator<Item = &str>,
) -> Result<Vec<site::Model>, DbErr> {
    let nobody = Vec::<String>::new;
    let named = runique::sea_orm::Condition::any()
        .add(site::Column::WikiEditorRoleIds.ne(nobody()))
        .add(site::Column::BlogEditorRoleIds.ne(nobody()));
    site::Entity::find()
        .filter(site::Column::GuildId.is_in(guild_ids))
        .filter(site::Column::SuspendedAt.is_null())
        .filter(named)
        .limit(MOST_SITES)
        .all(db)
        .await
}

/// The site with the pages the member writes; `None` when they write none of
/// its kinds.
async fn written_by(
    db: &ADb,
    user_id: &str,
    guild: &Guild,
    site: site::Model,
) -> Result<Option<WrittenSite>, DbErr> {
    // Someone Discord can't tell about holds no role, as in the bot.
    let member = server::member(&guild.id, user_id).await.ok();
    let Some(member) = member.as_deref().and_then(Option::as_ref) else {
        return Ok(None);
    };
    let holds = |roles: &Option<Vec<String>>| {
        let mut roles = roles.iter().flatten();
        roles.any(|role| member.has_role(role))
    };
    let (wiki, blog) = (
        holds(&site.wiki_editor_role_ids),
        holds(&site.blog_editor_role_ids),
    );
    if !wiki && !blog {
        return Ok(None);
    }
    let modules = state::modules(db, &guild.id).await?;
    let mut kinds = Vec::new();
    if modules.site && modules.site_wiki && wiki {
        kinds.push(SitePageKind::Wiki);
    }
    if modules.site && modules.site_blog && blog {
        kinds.push(SitePageKind::Blog);
    }
    if kinds.is_empty() {
        return Ok(None);
    }
    let names = kinds.iter().map(|kind| kind.db_value()).collect();
    let pages = state::pages_of(db, &site.id, kinds).await?;
    let icon = guild.icon.as_deref();
    Ok(Some(WrittenSite {
        guild_id: guild.id.clone(),
        guild_name: guild.name.clone(),
        guild_icon: icon.map(|hash| server_icon(&guild.id, hash, ICON)),
        site: ShownSite {
            url: format!("{}/s/{}", SETTINGS.dashboard_url, site.slug),
            slug: site.slug,
            name: site.name,
        },
        kinds: names,
        pages,
    }))
}
