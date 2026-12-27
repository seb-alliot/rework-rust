//! The channels, the roles and the members the entries name.
use runique::prelude::*;

use super::entries::LogEntry;
use base_discord::server_content::server::{Server, kind, server};
use dashboard_frame::visit::member_visit::Visit;
use named_members::Identity;
use page_journal_table::details::{Author, Names};
use tools::{
    page::page_links::link_to,
    people::{boost_badges::BoostBadge, initial_avatars::own_avatar},
    writing::translated_texts::text,
};

/// Asked for at once, and as many times at the most.
const MEMBERS_AT_ONCE: usize = 100;
const MOST_TIMES: usize = 3;

pub struct ServerNames {
    server: Arc<Option<Server>>,
    /// Without a sign before them, for the texts.
    pub names: Names,
    members: HashMap<String, Identity>,
    /// Whether the member may open the files of the others.
    are_files_open: bool,
}

/// Someone, as the components of the logs show them.
#[derive(Clone, Serialize)]
pub struct Person {
    pub name: String,
    pub avatar_url: Option<String>,
    pub handle: Option<String>,
    pub boost: Option<BoostBadge>,
    /// Their file, for who may open it.
    pub file: Option<String>,
}

impl ServerNames {
    pub async fn of(visit: &Visit, are_files_open: bool) -> Self {
        let guild_id = visit.guild_id();
        let server = server(guild_id).await.unwrap_or_else(|_| {
            tracing::warn!(guild_id, "salons et rôles des journaux illisibles");
            Arc::new(None)
        });
        let mut names = Names {
            guild_id: guild_id.to_string(),
            ..Names::default()
        };
        if let Some(server) = server.as_ref() {
            let channels = server.channels.iter();
            names.channels = channels
                .map(|channel| (channel.id.clone(), channel.name.clone()))
                .collect();
            let roles = server.roles.iter();
            names.roles = roles
                .map(|role| (role.id.clone(), role.name.clone()))
                .collect();
        }
        Self {
            server,
            names,
            members: HashMap::new(),
            are_files_open,
        }
    }

    /// Finds who `entries` name.
    pub async fn name_members<'a>(
        &mut self,
        visit: &Visit,
        entries: impl Iterator<Item = &'a LogEntry>,
    ) {
        let mut ids: Vec<&str> = entries.flat_map(LogEntry::members).collect();
        ids.retain(|id| {
            !self.names.channels.contains_key(*id) && !self.names.roles.contains_key(*id)
        });
        ids.sort_unstable();
        ids.dedup();
        for ids in ids.chunks(MEMBERS_AT_ONCE).take(MOST_TIMES) {
            self.members
                .extend(named_members::members(visit, ids).await);
        }
        let named = self.members.iter().map(|(id, member)| {
            let name = member.username.as_ref().unwrap_or(&member.display_name);
            (id.clone(), name.clone())
        });
        self.names.members = named.collect();
    }

    /// `# name`, with the sign of its kind; `None` without a channel.
    pub fn channel(&self, id: Option<&str>) -> Option<String> {
        let id = id.filter(|id| !id.is_empty())?;
        let channels = self.server.iter().flat_map(|server| &server.channels);
        let Some(channel) = channels.into_iter().find(|channel| channel.id == id) else {
            return Some(text("lg_unknown_channel"));
        };
        let sign = match channel.kind {
            kind::CATEGORY => return Some(channel.name.clone()),
            kind::VOICE | kind::STAGE => "🔊",
            kind::FORUM => "💬",
            kind::MEDIA => "📷",
            kind::ANNOUNCEMENT => "📢",
            kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD => "🧵",
            _ => "#",
        };
        Some(format!("{sign} {}", channel.name))
    }

    pub fn role_name(&self, id: &str) -> Option<&str> {
        self.names.roles.get(id).map(String::as_str)
    }

    pub fn author(&self, author: &Author) -> Person {
        self.person(author.id.as_deref(), &author.name)
    }

    /// `name`: the one the entry gives them.
    pub fn person(&self, id: Option<&str>, name: &str) -> Person {
        let known = id.and_then(|id| self.members.get(id));
        let handle = known.and_then(|member| member.username.as_ref());
        let boosting_since = known.and_then(|member| member.boosting_since);
        Person {
            name: name.to_string(),
            avatar_url: own_avatar(known.and_then(|member| member.avatar_url.as_deref())),
            handle: handle.map(|name| format!("@{name}")),
            boost: boosting_since.map(BoostBadge::since),
            file: id.filter(|_| self.are_files_open).map(|id| {
                let path = format!("/members/{id}/case");
                link_to(&self.names.guild_id, &path)
            }),
        }
    }
}
