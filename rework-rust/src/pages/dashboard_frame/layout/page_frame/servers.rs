//! The servers a member goes to from the bar above the pages.
use runique::prelude::Serialize;

use super::image_url;
use guild_core::user::{joined_guilds::JoinedGuild, views::OpenGuild};
use tools::{
    page::page_links::home_of,
    writing::translated_texts::{text, text_with},
};

#[derive(Clone, Default, Serialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    icon_url: Option<String>,
    href: String,
    current: bool,
    /// `admin`, `moderator`, or `member` where the dashboard is closed to them.
    access_level: &'static str,
    is_staff: bool,
}

/// A server, and the one of its staff under it.
#[derive(Serialize)]
pub struct ServerGroup {
    main: Server,
    staff: Option<Server>,
}

/// The staff's server from the main one, or the other way.
#[derive(Serialize)]
pub(super) struct Paired {
    label: String,
    title: String,
    href: String,
}

impl Server {
    /// The one shown to who isn't on it.
    pub(super) fn unlisted(id: &str, name: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            href: home_of(id),
            current: true,
            ..Self::default()
        }
    }

    fn of(guild: &OpenGuild, current: Option<&str>) -> Self {
        Self {
            id: guild.id.to_string(),
            name: guild.name.to_string(),
            icon_url: image_url("icons", guild.id, guild.icon),
            href: home_of(guild.id),
            current: current == Some(guild.id),
            access_level: guild.access_level,
            is_staff: guild.is_staff_server,
        }
    }
}

impl ServerGroup {
    /// A staff's server is alone only for who doesn't have the main one.
    pub fn among(guilds: &[OpenGuild], current: Option<&str>) -> Vec<Self> {
        let paired = |guild: &OpenGuild| {
            let id = guild.paired_guild_id.as_deref()?;
            guilds.iter().find(|other| other.id == id)
        };
        guilds
            .iter()
            .filter(|guild| !guild.is_staff_server || paired(guild).is_none())
            .map(|main| Self {
                main: Server::of(main, current),
                staff: paired(main)
                    .filter(|other| other.is_staff_server)
                    .map(|staff| Server::of(staff, current)),
            })
            .collect()
    }

    /// A server the member is on without opening its dashboard.
    pub fn of_member(guild: &JoinedGuild, current: Option<&str>) -> Self {
        let main = Server {
            id: guild.id.clone(),
            name: guild.name.clone(),
            icon_url: image_url("icons", &guild.id, guild.icon.as_deref()),
            href: home_of(&guild.id),
            current: current == Some(guild.id.as_str()),
            access_level: "member",
            is_staff: false,
        };
        Self { main, staff: None }
    }

    /// Switching servers then stays on `page`, which isn't in the dashboard.
    pub fn stay_on(&mut self, page: &str) {
        for server in std::iter::once(&mut self.main).chain(&mut self.staff) {
            server.href = format!("{page}?guild={}", server.id);
        }
    }
}

impl Paired {
    pub(super) fn of(here: &OpenGuild, guilds: &[OpenGuild]) -> Option<Self> {
        let id = here.paired_guild_id.as_deref()?;
        let paired = guilds.iter().find(|guild| guild.id == id)?;
        Some(Self {
            label: text(if paired.is_staff_server {
                "navbar_staff_server"
            } else {
                "navbar_main_server"
            }),
            title: text_with("nav_switch_to_paired", &[("name", paired.name)]),
            href: home_of(paired.id),
        })
    }
}

/// What the bar above says of the servers of a member.
pub(super) struct Servers {
    /// `None` for who administers the bot from outside the server.
    pub(super) here: Option<Server>,
    /// All of them, by name.
    pub(super) list: Vec<Server>,
    pub(super) groups: Vec<ServerGroup>,
    pub(super) paired: Option<Paired>,
    pub(super) sees_billing: bool,
}

impl Servers {
    pub(super) fn among(guilds: &[OpenGuild], id: &str) -> Self {
        let here = guilds.iter().find(|guild| guild.id == id);
        Self {
            here: here.map(|here| Server::of(here, Some(id))),
            groups: ServerGroup::among(guilds, Some(id)),
            list: guilds
                .iter()
                .map(|guild| Server::of(guild, Some(id)))
                .collect(),
            paired: here.and_then(|here| Paired::of(here, guilds)),
            sees_billing: here.is_some_and(|here| here.billing_access),
        }
    }
}
