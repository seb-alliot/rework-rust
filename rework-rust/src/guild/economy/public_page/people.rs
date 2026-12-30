//! The clans the page shows, and the name of who nobody knows.
use runique::{prelude::*, translation::tf};

use base_cache::role_menus::role_sizes;
use base_discord::server_content::server::{self, Server};
use entities_community_life::clan;

/// The size of the pictures, in pixels.
pub const PICTURE: u16 = 128;

/// How many digits of their id tell apart those nobody knows.
const DIGITS_SHOWN: usize = 4;

/// The clans of a server and its roles. Discord silent, they are shown without
/// their color and their size.
#[derive(Default)]
pub struct Clans {
    pub all: Vec<clan::Model>,
    server: Option<Arc<Option<Server>>>,
    sizes: HashMap<String, i64>,
}

impl Clans {
    pub async fn read(engine: &AEngine, guild_id: &str, data_id: &str) -> Result<Self, DbErr> {
        let (all, server, sizes) = tokio::join!(
            search!(clan::Entity => GuildId eq data_id, asc Name).all(&engine.db),
            server::server(guild_id),
            role_sizes(engine, guild_id),
        );
        let sizes = sizes.unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id, "effectif des clans illisible sur Discord");
            HashMap::new()
        });
        Ok(Self {
            all: all?,
            server: server.ok(),
            sizes,
        })
    }

    /// The color of the role of `clan`; Discord gives 0 to one without.
    pub fn color_of(&self, clan: &clan::Model) -> Option<String> {
        let server = self.server.as_deref()?.as_ref()?;
        let role = server.roles.iter().find(|role| role.id == clan.role_id)?;
        (role.color != 0).then(|| format!("#{:06x}", role.color))
    }

    pub fn size_of(&self, clan: &clan::Model) -> i64 {
        self.sizes.get(&clan.role_id).copied().unwrap_or(0)
    }
}

/// `Aventurier 1234`: those who left stay apart from each other.
pub fn unknown_adventurer(user_id: &str) -> String {
    let start = user_id.len().saturating_sub(DIGITS_SHOWN);
    let end = user_id.get(start..).unwrap_or(user_id);
    tf("api.unnamed_adventurer", &[end]).to_string()
}
