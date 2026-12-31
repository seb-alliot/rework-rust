//! What a server chose for its trap.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_database::server_part::ServerPart;
use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::kept_as;
use entities_servers::guild::{self, SanctionType};

/// How long a trap is believed without reading it again: this is asked at every message.
const FRESH_FOR: Duration = Duration::from_secs(5);

#[derive(Deserialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
struct Trap {
    honeypot_enabled: bool,
    honeypot_channel_id: Option<String>,
}

/// The channel of the trap of each server, `None` without one.
static TRAPS: LazyLock<ShortMemory<Option<String>>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// Whether the channel is the trap of the server, up to a few seconds late: who is caught has
/// [`Settings`] read before anything happens to them.
pub async fn is_trap(engine: &AEngine, guild_id: &str, channel_id: &str) -> Result<bool, DbErr> {
    let trap = TRAPS.recent(guild_id, trap_of(engine, guild_id)).await?;
    Ok(trap.as_deref() == Some(channel_id))
}

async fn trap_of(engine: &AEngine, guild_id: &str) -> Result<Option<String>, DbErr> {
    let kept = kept_as::<Trap>(engine, &format!("guild:{guild_id}:config")).await;
    let trap = match kept {
        Some(trap) => Some(trap),
        None => Trap::of_server(&engine.db, guild_id).await?,
    };
    let trap = trap.filter(|trap| trap.honeypot_enabled);
    Ok(trap.and_then(|trap| trap.honeypot_channel_id))
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct Settings {
    honeypot_enabled: bool,
    honeypot_channel_id: Option<String>,
    pub honeypot_sanction: SanctionType,
    honeypot_duration_min: Option<i32>,
    pub honeypot_reinvite: bool,
    pub honeypot_grace_seconds: i32,
    pub public_channel_id: Option<String>,
    base_staff_role_id: Option<String>,
    moderator_role_id: Option<String>,
    test_staff_role_id: Option<String>,
    pub automod_warn_weight: i32,
}

impl Settings {
    /// `None` when the channel isn't the trap of the server any more.
    pub async fn of_trap(
        db: &ADb,
        guild_id: &str,
        channel_id: &str,
    ) -> Result<Option<Self>, DbErr> {
        let settings = Self::of_server(db, guild_id).await?;
        Ok(settings.filter(|settings| {
            settings.honeypot_enabled && settings.honeypot_channel_id.as_deref() == Some(channel_id)
        }))
    }

    /// `None`: for good, or as long as Discord allows.
    pub fn minutes(&self) -> Option<i32> {
        self.honeypot_duration_min.filter(|minutes| *minutes != 0)
    }

    /// Whether the role is one of the staff, whom the trap lets go.
    pub fn is_of_staff(&self, role_id: &str) -> bool {
        let staff = [
            &self.base_staff_role_id,
            &self.moderator_role_id,
            &self.test_staff_role_id,
        ];
        staff.iter().any(|role| role.as_deref() == Some(role_id))
    }
}
