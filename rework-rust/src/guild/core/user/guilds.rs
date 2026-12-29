//! The Discord servers of a member and of the bot.
use std::time::Duration;

use runique::prelude::{Arc, Deserialize, Deserializer, LazyLock, tracing};

use base_discord::{
    DiscordError,
    requests::{
        api,
        recent::{Recent, STALE_TTL},
    },
    rights::permissions,
};

/// The most servers Discord gives at once.
const PAGE: usize = 200;

const MEMBER_TTL: Duration = Duration::from_secs(60);

/// Short: the dashboard waits 6 seconds for a server the bot was just added to.
const BOT_TTL: Duration = Duration::from_secs(3);

#[derive(Deserialize)]
pub struct Guild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    #[serde(default)]
    pub owner: bool,
    #[serde(default, deserialize_with = "permissions::written")]
    permissions: u128,
    /// Whether Discord lists it to everyone.
    #[serde(default, rename = "features", deserialize_with = "discoverable")]
    pub is_discoverable: bool,
}

fn discoverable<'de, D: Deserializer<'de>>(features: D) -> Result<bool, D::Error> {
    let features = Vec::<String>::deserialize(features)?;
    Ok(features.iter().any(|feature| feature == "DISCOVERABLE"))
}

impl Guild {
    /// Whether Discord lets its holder manage the server.
    pub fn is_admin(&self) -> bool {
        permissions::manage_server(self.permissions)
    }
}

pub type Guilds = Arc<Vec<Guild>>;

static MEMBERS: LazyLock<Recent<Vec<Guild>>> = LazyLock::new(|| Recent::new(MEMBER_TTL, STALE_TTL));

static BOT: LazyLock<Recent<Vec<Guild>>> = LazyLock::new(|| Recent::new(BOT_TTL, STALE_TTL));

/// The servers of the member `user_id`, asked again at once with `refresh`.
pub async fn of_member(
    user_id: &str,
    access_token: &str,
    refresh: bool,
) -> Result<Guilds, DiscordError> {
    let authorization = format!("Bearer {access_token}");
    // Said when Discord is asked, not for each page the same failure serves.
    let asked = async {
        ask(&authorization)
            .await
            .inspect_err(|error| tracing::warn!(%error, "serveurs du membre indisponibles"))
    };
    MEMBERS.get(user_id, refresh, asked).await
}

/// The servers the bot is in, whichever of its shards serves them.
pub async fn of_bot() -> Result<Guilds, DiscordError> {
    BOT.get("", false, ask(&api::bot_authorization())).await
}

async fn ask(authorization: &str) -> Result<Vec<Guild>, DiscordError> {
    let mut guilds: Vec<Guild> = Vec::new();
    loop {
        let mut path = format!("/users/@me/guilds?limit={PAGE}");
        if let Some(last) = guilds.last() {
            path.push_str("&after=");
            path.push_str(&last.id);
        }
        let page: Vec<Guild> = api::get(&path, authorization).await?;
        let complete = page.len() < PAGE;
        guilds.extend(page);
        if complete {
            return Ok(guilds);
        }
    }
}
