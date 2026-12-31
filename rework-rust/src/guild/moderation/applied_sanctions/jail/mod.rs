//! The quarantine of a member (« Jail »): they stay on the server but see none of it.
//! Their roles are taken, a role opening a channel would undo it, and given back when
//! it is lifted.
// Bot: jailService.ts.
mod entered;
mod left;
mod nickname;
mod returned;
pub mod setup;

use runique::prelude::*;
use runique::sea_orm::ConnectionTrait;

use base_discord::rights::reach::BotReach;
use base_web::response::Failure;
use entities_protection::{member_jail as jail, raid_protection_config as settings};

pub(super) use entered::{Entry, imprison};
pub(crate) use left::release_one;
pub use left::{Release, release};
pub use returned::hold_again;

/// What puts a member in quarantine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Manual,
    AccountAge,
    /// The AutoMod of Discord blocked their profile, until it is changed.
    DiscordQuarantine,
    Vision,
    TagAutomod,
    LinkedAccount,
    /// The channel that traps spam bots.
    Honeypot,
    /// The tag of a refused server, shown beside their name.
    ServerTag,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Self::Manual => "MANUAL",
            Self::AccountAge => "ACCOUNT_AGE",
            Self::DiscordQuarantine => "DISCORD_QUARANTINE",
            Self::Vision => "VISION",
            Self::TagAutomod => "TAG_AUTOMOD",
            Self::LinkedAccount => "LINKED_ACCOUNT",
            Self::Honeypot => "HONEYPOT",
            Self::ServerTag => "SERVER_TAG",
        }
    }
}

/// What the server chose for its quarantine.
struct Settings {
    role_id: Option<String>,
    channel_id: Option<String>,
    strips_roles: bool,
    locks_nickname: bool,
}

async fn settings_of(db: &ADb, guild_id: &str) -> Result<Settings, DbErr> {
    let row = search!(settings::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .columns([
            settings::Column::JailRoleId,
            settings::Column::JailChannelId,
            settings::Column::JailStripRoles,
            settings::Column::JailNicknameLock,
        ])
        .into_tuple::<(Option<String>, Option<String>, bool, bool)>()
        .one(db)
        .await?;
    let (role_id, channel_id, strips_roles, locks_nickname) =
        row.unwrap_or((None, None, true, false));
    Ok(Settings {
        role_id: role_id.filter(|id| !id.is_empty()),
        channel_id: channel_id.filter(|id| !id.is_empty()),
        strips_roles,
        locks_nickname,
    })
}

/// Whether the server has a quarantine: its role is chosen and still exists.
pub async fn is_set_up(db: &ADb, guild_id: &str) -> Result<bool, Failure> {
    let Some(role_id) = settings_of(db, guild_id).await?.role_id else {
        return Ok(false);
    };
    let reach = BotReach::with_roles(guild_id, &[&role_id]).await?;
    Ok(reach.knows(&role_id))
}

pub async fn of_member(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Option<jail::Model>, DbErr> {
    search!(jail::Entity => GuildId eq data_id, UserId eq user_id)
        .first(db)
        .await
}

/// Names the sanction the quarantine comes from: its end closes both.
pub(super) async fn attach<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    user_id: &str,
    sanction_id: &str,
) -> Result<(), DbErr> {
    let attached = jail::ActiveModel {
        sanction_id: Set(Some(sanction_id.to_string())),
        ..<jail::ActiveModel as Default>::default()
    };
    jail::Entity::update_many()
        .set(attached)
        .filter(jail::Column::GuildId.eq(data_id))
        .filter(jail::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(())
}
