//! What is known of a server, whether the bot is in it or not: what Discord
//! shows of it to anyone, else what was kept of it
//! (`resolveExternalGuild` of the bot).
use runique::chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};

use super::kept_sheets::keep;
use base_database::db::now;
use base_discord::server_content::previews::{self, Preview};
use base_discord_people::identities::{image_format, tag_badge};
use entities_measures::{discord_asset_source as asset, discord_external_guild as known};
use guild_core::user::guilds;

const IMAGES: &str = "https://cdn.discordapp.com";
/// What is kept of a server is read again past it.
pub(super) const KEPT_HOURS: i64 = 6;

pub(super) struct Described {
    pub name: Option<String>,
    pub icon: Option<String>,
    pub banner_url: Option<String>,
    pub description: Option<String>,
    pub member_count: Option<i64>,
    pub online_count: Option<i64>,
    pub tag: Option<String>,
    badge: Option<String>,
    pub bot_present: bool,
    /// Where it was learned: `cache` for a server of the bot, `preview`,
    /// `widget`, `asset` or `tag`.
    pub source: String,
}

impl Described {
    pub fn icon_url(&self, server_id: &str) -> Option<String> {
        icon_address(server_id, self.icon.as_deref())
    }

    pub fn badge_url(&self, server_id: &str) -> Option<String> {
        badge_address(server_id, self.badge.as_deref())
    }
}

/// Where Discord serves the icon. Some are kept as a whole address already.
pub(super) fn icon_address(server_id: &str, icon: Option<&str>) -> Option<String> {
    let icon = icon.filter(|icon| !icon.is_empty())?;
    if icon.starts_with("http://") || icon.starts_with("https://") {
        return Some(icon.to_string());
    }
    let kind = if icon.starts_with("a_") { "gif" } else { "png" };
    Some(format!("{IMAGES}/icons/{server_id}/{icon}.{kind}?size=128"))
}

pub(super) fn badge_address(server_id: &str, badge: Option<&str>) -> Option<String> {
    let badge = badge.filter(|badge| !badge.is_empty())?;
    Some(tag_badge(server_id, badge))
}

/// The picture behind the invitations of a server.
fn splash_of(preview: &Preview) -> Option<String> {
    let id = &preview.id;
    let (folder, hash) = match (&preview.discovery_splash, &preview.splash) {
        (Some(hash), _) => ("discovery-splashes", hash),
        (None, Some(hash)) => ("splashes", hash),
        (None, None) => return None,
    };
    let kind = image_format(hash);
    Some(format!("{IMAGES}/{folder}/{id}/{hash}.{kind}?size=1024"))
}

/// Whether the bot is in the server; unknown counts for no.
pub(super) async fn is_of_bot(server_id: &str) -> bool {
    match guilds::of_bot().await {
        Ok(servers) => servers.iter().any(|server| server.id == server_id),
        Err(error) => {
            tracing::warn!(%error, "serveurs du bot illisibles");
            false
        }
    }
}

/// What is known of the server, read again on Discord when it is old. A server
/// Discord hides is described with what was kept of it.
pub(super) async fn described(db: &ADb, server_id: &str) -> Result<Described, DbErr> {
    let (kept, bot_present, preview) = tokio::join!(
        known::Entity::find_by_id(server_id.to_string()).one(db),
        is_of_bot(server_id),
        previews::recent(server_id),
    );
    let kept = kept?;
    let preview = preview.ok();
    let preview = preview
        .as_ref()
        .and_then(|preview| preview.as_ref().as_ref());
    let is_due = kept
        .as_ref()
        .is_none_or(|kept| now() - kept.resolved_at >= TimeDelta::hours(KEPT_HOURS));

    let mut described = match kept {
        Some(kept) => Described {
            name: Some(kept.name).filter(|name| !name.is_empty()),
            icon: kept.icon,
            banner_url: None,
            description: kept.description,
            member_count: kept.member_count.map(i64::from),
            online_count: kept.online_count.map(i64::from),
            tag: kept.tag,
            badge: kept.badge,
            bot_present,
            source: kept.source,
        },
        None => of_its_emojis(db, server_id, bot_present).await?,
    };
    let mut is_told = false;
    if let Some(preview) = preview {
        described.name = Some(preview.name.clone());
        described.icon = preview.icon.clone().or(described.icon);
        described.banner_url = splash_of(preview);
        described.description = preview.description.clone().or(described.description);
        described.member_count = preview.member_count.or(described.member_count);
        described.online_count = preview.presence_count.or(described.online_count);
        // A sheet first learned publicly doesn't become private.
        if !bot_present {
            described.source = "preview".to_string();
        }
        is_told = true;
    } else if !bot_present
        && let Ok(widget) = previews::recent_widget(server_id).await
        && let Some(widget) = widget.as_ref()
    {
        described.name = Some(widget.name.clone());
        described.online_count = widget.presence_count.or(described.online_count);
        described.source = "widget".to_string();
        is_told = true;
    }
    // What Discord hides isn't due again at once: the date says it was tried.
    if is_due && (is_told || described.name.is_some()) {
        keep(db, server_id, &described, preview).await?;
    }
    Ok(described)
}

/// A server nothing was kept of but the emojis seen here.
async fn of_its_emojis(db: &ADb, server_id: &str, bot_present: bool) -> Result<Described, DbErr> {
    let seen = search!(asset::Entity => SourceGuildId eq server_id, SourceGuildName not_null)
        .into_select()
        .select_only()
        .columns([
            asset::Column::SourceGuildName,
            asset::Column::SourceGuildIcon,
        ])
        .into_tuple::<(Option<String>, Option<String>)>()
        .one(db)
        .await?;
    let source = match (bot_present, seen.is_some()) {
        (true, _) => "cache",
        (false, true) => "asset",
        (false, false) => "tag",
    };
    let (name, icon) = seen.unwrap_or_default();
    Ok(Described {
        name,
        icon,
        banner_url: None,
        description: None,
        member_count: None,
        online_count: None,
        tag: None,
        badge: None,
        bot_present,
        source: source.to_string(),
    })
}
