//! Who may open a server's dashboard, and what they may do there.
pub mod activity;
mod doing;
mod gate;

use runique::{prelude::*, utils::aliases::ADb};

pub use self::{
    doing::Doing,
    gate::{BeingSetUp, InGuild, Own},
};
use crate::user::access::{self as member_access, Rules};
use base_discord::server_content::server;
use base_settings::SETTINGS;
use base_web::{custom_domain::is_closed_here, response::Failure};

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

/// Whether a server whose setup ended at `set_up_at` is still in it: it then has no
/// dashboard, only its setup.
pub fn is_being_set_up(set_up_at: Option<NaiveDateTime>) -> bool {
    SETTINGS.onboarding && set_up_at.is_none()
}

/// The member's access to a server's dashboard; `None` when it is closed to
/// them.
pub async fn resolve(db: &ADb, guild_id: &str, user_id: &str) -> Result<Option<Access>, Failure> {
    let (access, _) = resolve_with_setup(db, guild_id, user_id).await?;
    Ok(access)
}

/// The same, and whether the server is still being set up: both are read in its row. One
/// the database doesn't know isn't.
async fn resolve_with_setup(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<(Option<Access>, bool), Failure> {
    let ids = [guild_id];
    let (is_bot_admin, rules) = tokio::try_join!(
        member_access::is_bot_admin(db, user_id),
        member_access::rules(db, &ids),
    )?;
    if is_closed_here(guild_id, is_bot_admin) {
        return Ok((None, false));
    }
    let Some(rules) = rules.get(guild_id) else {
        return Ok((is_bot_admin.then_some(Access::BotAdmin), false));
    };
    let access = match by_rules(db, guild_id, user_id, rules).await {
        Ok(Some(Access::Admin)) => Some(Access::Admin),
        _ if is_bot_admin => Some(Access::BotAdmin),
        access => access?,
    };
    Ok((access, is_being_set_up(rules.set_up_at)))
}

/// The access their place on the server gives them; `None` without any.
pub async fn of_member(db: &ADb, guild_id: &str, user_id: &str) -> Result<Option<Access>, Failure> {
    let rules = member_access::rules(db, &[guild_id]).await?;
    match rules.get(guild_id) {
        Some(rules) => by_rules(db, guild_id, user_id, rules).await,
        None => Ok(None),
    }
}

async fn by_rules(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    rules: &Rules,
) -> Result<Option<Access>, Failure> {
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
    let is_tutor = member_access::tutors_in_staff(db, user_id, guild_id).await?;
    Ok(is_tutor.map(|is_tutor| {
        if is_tutor {
            Access::Moderator
        } else {
            Access::Viewer
        }
    }))
}
