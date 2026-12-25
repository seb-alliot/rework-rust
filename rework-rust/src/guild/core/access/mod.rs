//! Who may open a server's dashboard, and what they may do there.
pub mod activity;
mod doing;
mod gate;

use runique::{prelude::*, utils::aliases::ADb};

pub use self::{
    doing::Doing,
    gate::{InGuild, Own},
};
use crate::{network::data_server, user::access as member_access};
use base::{common::web::response::Failure, discord::server_content::server};
use entities_team::staff_member;

/// What a member may do on a server's dashboard.
#[derive(Clone, Copy, PartialEq)]
pub enum Access {
    /// Manages the server on Discord.
    Admin,
    /// Administers the bot, hence every server: their writes are logged.
    BotAdmin,
    Moderator,
    /// In the staff, with no right of their own.
    Viewer,
}

impl Access {
    pub fn can_manage_settings(self) -> bool {
        matches!(self, Self::Admin | Self::BotAdmin)
    }

    pub fn can_moderate(self) -> bool {
        self != Self::Viewer
    }

    /// The level the dashboard knows: it has no other one.
    pub fn level(self) -> &'static str {
        if self.can_manage_settings() {
            "admin"
        } else {
            "moderator"
        }
    }
}

/// The member's access to a server's dashboard; `None` when it is closed to
/// them.
pub async fn resolve(db: &ADb, guild_id: &str, user_id: &str) -> Result<Option<Access>, Failure> {
    let (is_bot_admin, access) = tokio::join!(
        member_access::is_bot_admin(db, user_id),
        of_member(db, guild_id, user_id),
    );
    let is_bot_admin = is_bot_admin?;
    match access {
        Ok(Some(Access::Admin)) => Ok(Some(Access::Admin)),
        _ if is_bot_admin => Ok(Some(Access::BotAdmin)),
        access => access,
    }
}

/// The access their place on the server gives them; `None` without any.
pub async fn of_member(db: &ADb, guild_id: &str, user_id: &str) -> Result<Option<Access>, Failure> {
    let rules = member_access::rules(db, &[guild_id]).await?;
    let Some(rules) = rules.get(guild_id) else {
        return Ok(None);
    };
    let (server, member) =
        tokio::try_join!(server::server(guild_id), server::member(guild_id, user_id))?;
    let (Some(server), Some(member)) = (&*server, &*member) else {
        return Ok(None);
    };

    if server.is_admin(member) {
        return Ok(Some(Access::Admin));
    }
    if rules
        .moderator_role_id
        .as_deref()
        .is_some_and(|role| member.has_role(role))
    {
        return Ok(Some(Access::Moderator));
    }
    let data_id = data_server(db, guild_id).await;
    let is_tutor = staff_member::Entity::find()
        .select_only()
        .column(staff_member::Column::IsTutor)
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(staff_member::Column::UserId.eq(user_id))
        .into_tuple::<bool>()
        .one(db);
    let guild_ids = [guild_id];
    let (staffed, is_tutor) =
        tokio::try_join!(member_access::staffed(db, user_id, &guild_ids), is_tutor)?;
    if staffed.is_empty() {
        return Ok(None);
    }
    Ok(Some(if is_tutor == Some(true) {
        Access::Moderator
    } else {
        Access::Viewer
    }))
}
