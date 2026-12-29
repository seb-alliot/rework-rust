//! Who and what the page names: the members, their clan and its color.
use runique::{prelude::*, translation::tf, utils::aliases::ADb};

use super::answers::Face;
use base_discord::server_content::server::{self, Member, Role, Server};
use base_discord_people::present_members::{Known, known_members};
use entities_community_life::clan;
use guild_progression::clans::WHOLE_CLAN;

/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// The clans of a server and its roles. Discord silent, the page is shown
/// without the colors.
pub struct Clans {
    pub all: Vec<clan::Model>,
    server: Option<Arc<Option<Server>>>,
}

/// A role's color; Discord gives 0 to one without.
fn color(role: &Role) -> Option<String> {
    (role.color != 0).then(|| format!("#{:06x}", role.color))
}

impl Clans {
    pub async fn read(db: &ADb, guild_id: &str, data_id: &str) -> Result<Self, DbErr> {
        let (all, server) = tokio::join!(
            search!(clan::Entity => GuildId eq data_id, asc Name).all(db),
            server::server(guild_id),
        );
        Ok(Self {
            all: all?,
            server: server.ok(),
        })
    }

    pub fn role(&self, role_id: &str) -> Option<&Role> {
        let server = self.server.as_deref()?.as_ref()?;
        server.roles.iter().find(|role| role.id == role_id)
    }

    pub fn color_of_role(&self, role_id: &str) -> Option<String> {
        self.role(role_id).and_then(color)
    }

    pub fn named(&self, clan_id: &str) -> Option<&clan::Model> {
        self.all.iter().find(|clan| clan.id == clan_id)
    }

    pub fn name_of(&self, clan_id: &str) -> Option<String> {
        self.named(clan_id).map(|clan| clan.name.clone())
    }

    pub fn color_of(&self, clan_id: &str) -> Option<String> {
        let clan = self.named(clan_id)?;
        self.color_of_role(&clan.role_id)
    }

    /// The clan someone is in: their role says it.
    pub fn of_member(&self, member: &Member) -> Option<&clan::Model> {
        self.all.iter().find(|clan| member.has_role(&clan.role_id))
    }
}

/// The members the page names.
pub struct People(HashMap<String, Known>);

impl People {
    pub async fn read(
        db: &ADb,
        guild_id: &str,
        user_ids: impl IntoIterator<Item = &str>,
    ) -> Result<Self, DbErr> {
        let user_ids: HashSet<&str> = user_ids
            .into_iter()
            .filter(|user_id| *user_id != WHOLE_CLAN)
            .collect();
        let user_ids: Vec<&str> = user_ids.into_iter().collect();
        let known = known_members(db, guild_id, &user_ids, PICTURE).await?;
        Ok(Self(known))
    }

    pub fn face(&self, user_id: &str) -> Face {
        let who = self.0.get(user_id);
        let name = who.and_then(Known::shown_name);
        let picture = who.and_then(Known::picture);
        Face {
            display_name: name.map_or_else(
                || tf("api.unnamed_user", &[user_id]).to_string(),
                str::to_string,
            ),
            avatar_url: picture
                .filter(|address| !address.is_empty())
                .map(str::to_string),
        }
    }
}
