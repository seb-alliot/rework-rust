//! The filters of the inbox, and what they offer.
use std::fmt::Write as _;

use runique::prelude::*;

use super::{ARCHIVED, PATH, UNREAD, member_servers::MemberServers};
use entities_settings::notification::Model;
use guild_core::user::guilds::{self, Guild};
use member_notifications::{CATEGORIES, InboxQuery, is_category};
use tools::{
    page::{filter_links::CountedFilter, page_links::link_to},
    writing::translated_texts::{number, text},
};

#[derive(Serialize)]
pub(super) struct Choice {
    value: String,
    label: String,
}

/// The filters of the inbox, as its addresses write them.
#[derive(Clone, Copy)]
pub(super) struct Filters<'a> {
    pub(super) status: &'static str,
    pub(super) guild: Option<&'a str>,
    pub(super) category: Option<&'a str>,
}

impl<'a> Filters<'a> {
    pub(super) fn picked(asked: &'a InboxQuery) -> Self {
        Self {
            status: match asked.status.as_deref() {
                Some(UNREAD) => UNREAD,
                Some(ARCHIVED) => ARCHIVED,
                _ => "",
            },
            guild: asked.guild.as_deref(),
            category: asked.category.as_deref().filter(|name| is_category(name)),
        }
    }

    /// The inbox of the page's server `guild_id`, with these filters. Nothing to
    /// escape: they are known names and an identifier made of digits.
    pub(super) fn address(&self, guild_id: &str) -> String {
        let mut address = link_to(guild_id, &format!("{PATH}?status={}", self.status));
        for (name, value) in [("guild", self.guild), ("category", self.category)] {
            if let Some(value) = value {
                let _ = write!(address, "&{name}={value}");
            }
        }
        address
    }

    pub(super) fn tabs(self, servers: &MemberServers) -> Vec<CountedFilter> {
        let unread = servers.left_to_read();
        [
            ("", "ntf_status_inbox"),
            (UNREAD, "ntf_status_unread"),
            (ARCHIVED, "ntf_status_archived"),
        ]
        .into_iter()
        .map(|(status, label)| CountedFilter {
            label: text(label),
            href: Self { status, ..self }.address(&servers.guild_id),
            active: status == self.status,
            count: (status == UNREAD && unread > 0).then(|| number(unread)),
        })
        .collect()
    }
}

/// The names of the servers the notifications come from: the member's, then
/// those of the bot for a server they can no longer open.
pub(super) struct GuildNames<'a> {
    servers: &'a MemberServers,
    of_bot: Option<guilds::Guilds>,
}

impl<'a> GuildNames<'a> {
    pub(super) async fn for_inbox(servers: &'a MemberServers, notifications: &[Model]) -> Self {
        let mut names = Self {
            servers,
            of_bot: None,
        };
        let shown = notifications.iter().map(|entry| &entry.guild_id);
        if shown
            .chain(servers.unread.keys())
            .any(|id| names.find(id).is_none())
        {
            names.of_bot = guilds::of_bot()
                .await
                .inspect_err(|error| tracing::warn!(%error, "noms des serveurs indisponibles"))
                .ok();
        }
        names
    }

    pub(super) fn find(&self, id: &str) -> Option<&str> {
        let own = self.servers.opened.iter().find(|(own, _)| own == id);
        own.map(|(_, name)| name.as_str()).or_else(|| {
            let guilds: &[Guild] = self.of_bot.as_deref()?;
            let guild = guilds.iter().find(|guild| guild.id == id)?;
            Some(guild.name.as_str())
        })
    }

    /// The name of a server, else its identifier.
    pub(super) fn name(&self, id: &str) -> String {
        self.find(id).unwrap_or(id).to_string()
    }

    /// The servers to filter by: the member's, those with something to read, and
    /// the one picked.
    pub(super) fn choices(&self, picked: Option<&str>) -> Vec<Choice> {
        let mut ids: Vec<&str> = self
            .servers
            .opened
            .iter()
            .map(|(id, _)| id.as_str())
            .collect();
        for id in self.servers.unread.keys().map(String::as_str).chain(picked) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        std::iter::once(Choice::all("ntf_all_servers"))
            .chain(ids.into_iter().map(|id| Choice {
                value: id.to_string(),
                label: self.name(id),
            }))
            .collect()
    }
}

impl Choice {
    pub(super) fn all(label: &str) -> Self {
        Self {
            value: String::new(),
            label: text(label),
        }
    }
}

pub(super) fn category_choices() -> Vec<Choice> {
    std::iter::once(Choice::all("ntf_all_categories"))
        .chain(CATEGORIES.iter().map(|category| Choice {
            value: (*category).to_string(),
            label: text(&format!("ntf_cat_{category}")),
        }))
        .collect()
}
