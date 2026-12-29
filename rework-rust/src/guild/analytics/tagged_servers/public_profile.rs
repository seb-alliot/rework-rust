//! What a server shows of itself to anyone: its invitation, its page among
//! the servers Discord lists, its community site, what Discord gave it.
use runique::{prelude::*, utils::aliases::ADb};

use base_discord::server_content::{
    previews,
    server::{self, Server},
};
use base_settings::SETTINGS;
use base_writing::format::{IsoDate, created_at_of_id, without_accents};
use entities_websites::community_site as site;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownProfile {
    pub default_invite: Option<DefaultInvite>,
    pub discovery_url: Option<String>,
    pub discoverable: bool,
    pub site_url: Option<String>,
    pub features: Vec<String>,
    pub vanity_code: Option<String>,
    pub created_at: Option<IsoDate>,
    // Known only where the bot is.
    pub premium_tier: Option<u8>,
    pub boost_count: Option<i64>,
    pub locale: Option<String>,
    pub verification_level: Option<usize>,
}

/// An invitation open to anyone: those the bot follows aren't told here.
#[derive(Serialize)]
pub struct DefaultInvite {
    pub code: String,
    pub url: String,
    /// `vanity` or `widget`.
    pub kind: &'static str,
}

impl DefaultInvite {
    fn to(code: &str, kind: &'static str) -> Self {
        Self {
            code: code.to_string(),
            url: format!("https://discord.gg/{code}"),
            kind,
        }
    }
}

/// The profile of the server, and whether Discord answered for all of it.
pub(super) async fn profile_of(
    db: &ADb,
    server_id: &str,
    name: Option<&str>,
    bot_present: bool,
) -> Result<(ShownProfile, bool), DbErr> {
    let live = async {
        if bot_present {
            server::server(server_id).await
        } else {
            Ok(Arc::new(None))
        }
    };
    let site = search!(site::Entity => GuildId eq server_id, Published eq true)
        .into_select()
        .select_only()
        .column(site::Column::Slug)
        .into_tuple::<String>()
        .one(db);
    let (live, preview, site) = tokio::join!(live, previews::recent(server_id), site);
    let is_whole = live.is_ok() && preview.is_ok();
    let live: Arc<Option<Server>> = live.unwrap_or_else(|_| Arc::new(None));
    let live = (*live).as_ref();
    let preview = preview.ok();
    let preview = preview
        .as_ref()
        .and_then(|preview| preview.as_ref().as_ref());

    let vanity = live
        .and_then(|server| server.vanity_url_code.as_deref())
        .filter(|code| !code.is_empty());
    let default_invite = match vanity {
        Some(code) => Some(DefaultInvite::to(code, "vanity")),
        None => widget_invite(server_id).await,
    };
    let mut features = match (live, preview) {
        (Some(server), _) => server.protection.features.clone(),
        (None, Some(preview)) => preview.features.clone(),
        (None, None) => Vec::new(),
    };
    features.sort_unstable();
    // Discord shows the servers the bot isn't in only when they are listed.
    let discoverable = match live {
        Some(_) => features.iter().any(|feature| feature == "DISCOVERABLE"),
        None => preview.is_some(),
    };
    let profile = ShownProfile {
        default_invite,
        discovery_url: discoverable.then(|| discovery_page(server_id, name)),
        discoverable,
        site_url: site?.map(|slug| format!("{}/s/{slug}", SETTINGS.dashboard_url)),
        features,
        vanity_code: vanity.map(str::to_string),
        created_at: created_at_of_id(server_id).map(IsoDate),
        premium_tier: live.map(|server| server.premium_tier),
        boost_count: live.and_then(|server| server.boost_count),
        locale: live.and_then(|server| server.preferred_locale.clone()),
        verification_level: live.map(|server| server.protection.verification_level),
    };
    Ok((profile, is_whole))
}

async fn widget_invite(server_id: &str) -> Option<DefaultInvite> {
    let widget = previews::recent_widget(server_id).await.ok()?;
    let invite = (*widget).as_ref()?.instant_invite.as_deref()?;
    let code = invite.rsplit('/').next().filter(|code| !code.is_empty())?;
    Some(DefaultInvite::to(code, "widget"))
}

/// The page of the server among those Discord lists, its name in the address.
fn discovery_page(server_id: &str, name: Option<&str>) -> String {
    let mut slug = String::new();
    for letter in without_accents(name.unwrap_or_default()).chars() {
        let letter = letter.to_ascii_lowercase();
        if letter.is_ascii_alphanumeric() {
            slug.push(letter);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    if !slug.is_empty() && !slug.ends_with('-') {
        slug.push('-');
    }
    format!("https://discord.com/servers/{slug}{server_id}")
}
