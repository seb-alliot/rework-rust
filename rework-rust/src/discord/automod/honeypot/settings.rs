//! What a server chose for its trap.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use base_redis::shared_with_bot::kept_as;
use entities_servers::guild::{self, SanctionType};

/// How long a trap is believed without reading it again: this is asked at every message.
const FRESH_FOR: Duration = Duration::from_secs(5);
const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);

#[derive(Deserialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
struct Trap {
    honeypot_enabled: bool,
    honeypot_channel_id: Option<String>,
}

struct Known {
    /// `None` without a trap.
    channel_id: Option<String>,
    read_at: Instant,
}

/// By server.
static TRAPS: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Mutex::default);

/// Whether the channel is the trap of the server, up to a minute late: who is caught has
/// [`Settings`] read before anything happens to them.
pub async fn is_trap(engine: &AEngine, guild_id: &str, channel_id: &str) -> Result<bool, DbErr> {
    if let Some(is_trap) = remembered(guild_id, channel_id) {
        return Ok(is_trap);
    }
    let kept = kept_as::<Trap>(engine, &format!("guild:{guild_id}:config")).await;
    let trap = match kept {
        Some(trap) => Some(trap),
        None => {
            guild::Entity::find_by_id(guild_id)
                .into_partial_model::<Trap>()
                .one(&engine.db)
                .await?
        }
    };
    let trap = trap
        .filter(|trap| trap.honeypot_enabled)
        .and_then(|trap| trap.honeypot_channel_id);
    let is_trap = trap.as_deref() == Some(channel_id);
    let known = Known {
        channel_id: trap,
        read_at: Instant::now(),
    };
    let mut traps = TRAPS.lock().unwrap_or_else(PoisonError::into_inner);
    traps.retain(|_, known| known.read_at.elapsed() < FORGOTTEN_AFTER);
    traps.insert(guild_id.to_string(), known);
    Ok(is_trap)
}

/// `None` when it has to be read again.
fn remembered(guild_id: &str, channel_id: &str) -> Option<bool> {
    let traps = TRAPS.lock().unwrap_or_else(PoisonError::into_inner);
    let known = traps.get(guild_id)?;
    let is_fresh = known.read_at.elapsed() < FRESH_FOR;
    is_fresh.then(|| known.channel_id.as_deref() == Some(channel_id))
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
        let settings = guild::Entity::find_by_id(guild_id)
            .into_partial_model::<Self>()
            .one(db)
            .await?;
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
