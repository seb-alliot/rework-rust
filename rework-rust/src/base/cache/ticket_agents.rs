//! Who can take a ticket, kept for a minute: finding them asks Discord for
//! every member of the server.
//!
//! Past that minute the last list still serves at once, ten minutes at most,
//! while it is read again behind: on a large server, the first ticket opened
//! would otherwise show without its agents.
use std::{
    collections::{BTreeSet, HashSet},
    sync::{Arc, LazyLock, Mutex, PoisonError},
    time::{Duration, Instant},
};

use runique::{prelude::tracing, tokio};

use base_discord::{
    DiscordError,
    requests::recent::{Recent, STALE_TTL},
    server_content::server,
};
use base_discord_people::{identities::avatar_of, present_members::usual_picture};

const KEPT: Duration = Duration::from_secs(60);
const PICTURE: u16 = 64;

pub struct Agent {
    pub id: String,
    /// The name they show on the server.
    pub name: String,
    pub picture: String,
}

static AGENTS: LazyLock<Recent<Vec<Agent>>> = LazyLock::new(|| Recent::new(KEPT, STALE_TTL));

/// The servers whose list is being read again.
static READING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

/// Holds the turn of a server, given back however the reading ends.
struct Turn(String);

impl Turn {
    /// `None` when the server's list is already being read again.
    fn take(guild_id: &str) -> Option<Self> {
        let mut reading = READING.lock().unwrap_or_else(PoisonError::into_inner);
        reading
            .insert(guild_id.to_owned())
            .then(|| Self(guild_id.to_owned()))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut reading = READING.lock().unwrap_or_else(PoisonError::into_inner);
        reading.remove(&self.0);
    }
}

/// The members of the server among `staff`, or who hold one of the `roles`,
/// without the bots.
pub async fn agents_among(
    guild_id: &str,
    staff: &BTreeSet<String>,
    roles: &BTreeSet<String>,
) -> Result<Arc<Vec<Agent>>, DiscordError> {
    let listed = |ids: &BTreeSet<String>| {
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        ids.join(",")
    };
    let key = format!("{guild_id}:{}:{}", listed(staff), listed(roles));
    let Some((known, is_due)) = AGENTS.kept_and_due(&key) else {
        return AGENTS.get(&key, false, ask(guild_id, staff, roles)).await;
    };
    if is_due && let Some(turn) = Turn::take(guild_id) {
        read_again(turn, key, staff.clone(), roles.clone());
    }
    Ok(known)
}

/// Reads the list again without making anyone wait for it.
fn read_again(turn: Turn, key: String, staff: BTreeSet<String>, roles: BTreeSet<String>) {
    tokio::spawn(async move {
        let asked_at = Instant::now();
        match ask(&turn.0, &staff, &roles).await {
            Ok(agents) => AGENTS.renew(&key, agents, asked_at).await,
            Err(error) => {
                tracing::warn!(%error, "agents des tickets non relus, dernière liste gardée");
                AGENTS.renewal_failed(&key, error).await;
            }
        }
    });
}

async fn ask(
    guild_id: &str,
    staff: &BTreeSet<String>,
    roles: &BTreeSet<String>,
) -> Result<Vec<Agent>, DiscordError> {
    let members = server::ask_members(guild_id).await?;
    let agents = members
        .iter()
        .filter(|member| !member.user.bot)
        .filter(|member| {
            staff.contains(member.id()) || member.role_ids().any(|role| roles.contains(role))
        })
        .map(|member| Agent {
            id: member.id().to_owned(),
            name: member.shown_name().to_owned(),
            picture: avatar_of(guild_id, member, PICTURE)
                .unwrap_or_else(|| usual_picture(member.id())),
        })
        .collect();
    Ok(agents)
}
