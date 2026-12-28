//! What is known of a role: what the bot answers, else what Discord and the journal of
//! the server say of it, as `fetchRoleCard` of `logsData.ts`.
use runique::{prelude::*, translation::current_lang};

use base_discord::server_content::server::{self, Server};
use base_writing::journal_texts::translated;
use dashboard_frame::visit::member_visit::Visit;
use page_journal_table::details::Author;
use state_answer::read_state;

/// The most lines of the journal shown.
const MOST_ENTRIES: usize = 4;
/// What Discord gives to a role without a color.
const NO_COLOR: &str = "#000000";
/// The one shown in its place.
pub(super) const NEUTRAL_COLOR: &str = "#64748b";
/// What the journal writes for what happened on Discord itself.
const FROM_DISCORD: &str = "discord";

/// `/logs/roles/{role_id}`, as the bot answers it. What only the bot knows is `None`
/// without it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RoleCard {
    pub(super) name: String,
    color: String,
    pub(super) position: i64,
    pub(super) position_count: usize,
    pub(super) member_count: Option<usize>,
    pub(super) created_at: Option<DateTime<Utc>>,
    pub(super) hoist: Option<bool>,
    pub(super) mentionable: Option<bool>,
    pub(super) permissions: Vec<Permission>,
    /// The first four.
    pub(super) members: Vec<Holder>,
    pub(super) recent_entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Permission {
    pub(super) label: String,
    pub(super) granted: bool,
    pub(super) recently_changed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Holder {
    pub(super) id: String,
    pub(super) display_name: String,
    pub(super) avatar_url: Option<String>,
}

/// A line of the journal.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Entry {
    pub(super) id: String,
    user: String,
    action: String,
    source: String,
    details: String,
    pub(super) date_iso: DateTime<Utc>,
}

/// `/state`, of which only the journal is read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Journal {
    audit_trail: Vec<Entry>,
}

impl RoleCard {
    /// `None` for a role that is gone, or when nobody answers.
    pub(super) async fn ask(visit: &Visit, role_id: &str) -> Option<Self> {
        let path = format!("/logs/roles/{role_id}?locale={}", current_lang().code());
        if let Some(card) = visit.ask_bot(&path).await {
            return Some(card);
        }
        let server = match server::server(visit.guild_id()).await {
            Ok(server) => server,
            Err(error) => {
                tracing::warn!(%error, "serveur Discord illisible pour la fiche d'un rôle");
                return None;
            }
        };
        let mut card = Self::of_server(server.as_ref().as_ref()?, role_id)?;
        let journal = read_state::<Journal>(visit).await;
        card.recent_entries = journal
            .map(|journal| about(&card.name, journal.audit_trail))
            .unwrap_or_default();
        Some(card)
    }

    /// Among the roles a member may be given, as the lists of the dashboard.
    fn of_server(server: &Server, role_id: &str) -> Option<Self> {
        let is_listed = |role: &&server::Role| !server.is_everyone(role) && !role.managed;
        let role = server
            .roles
            .iter()
            .filter(is_listed)
            .find(|role| role.id == role_id)?;
        Some(Self {
            name: role.name.clone(),
            color: format!("#{:06x}", role.color),
            position: role.position,
            position_count: server.roles.iter().filter(is_listed).count(),
            member_count: None,
            created_at: None,
            hoist: None,
            mentionable: None,
            permissions: role
                .permission_names()
                .into_iter()
                .map(|name| Permission {
                    label: name.to_string(),
                    granted: true,
                    recently_changed: false,
                })
                .collect(),
            members: Vec::new(),
            recent_entries: Vec::new(),
        })
    }

    pub(super) fn color(&self) -> &str {
        if self.color == NO_COLOR {
            NEUTRAL_COLOR
        } else {
            &self.color
        }
    }
}

impl Entry {
    fn is_of_discord(&self) -> bool {
        self.source == FROM_DISCORD
    }

    /// Who did it, and what. Only what Discord told names them in its details: those of
    /// the staff name whom it was done to.
    pub(super) fn said(&self) -> String {
        let details = if self.is_of_discord() {
            &self.details
        } else {
            ""
        };
        format!(
            "{} · {}",
            Author::of(&self.user, details).name,
            translated(&self.action)
        )
    }
}

/// The latest changes of the staff that name the role.
fn about(role_name: &str, mut entries: Vec<Entry>) -> Vec<Entry> {
    let searched = role_name.to_lowercase();
    entries.retain(|entry| {
        let said = format!("{} {}", entry.action, entry.details).to_lowercase();
        !entry.is_of_discord() && said.contains(&searched)
    });
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.date_iso));
    entries.truncate(MOST_ENTRIES);
    entries
}
