//! The servers whose Wrapped the member may play: those whose dashboard they open, then
//! the others they are on.
use runique::prelude::*;

use super::PATH;
use base_auth::session::Session;
use base_web::response::Failure;
use dashboard_frame::layout::page_frame::{ServerGroup, image_url};
use guild_core::user::{joined_guilds::joined_guilds, views::Reachable};

#[derive(Clone, Serialize)]
pub(super) struct Server {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) icon_url: Option<String>,
}

/// The servers of a member.
pub(super) struct Mine {
    pub(super) servers: Vec<Server>,
    /// The same as they are picked.
    pub(super) groups: Vec<ServerGroup>,
    /// How many of the first ones open their dashboard to the member.
    pub(super) opened: usize,
    /// Whether those that don't couldn't be read.
    pub(super) is_unread: bool,
}

pub(super) async fn servers_of(engine: &AEngine, session: &Session, wanted: Option<&str>) -> Mine {
    let db = &engine.db;
    let (reachable, joined) = tokio::join!(
        Reachable::ask(db, session, false),
        joined_guilds(db, session)
    );
    let is_unread = joined.is_err();
    let joined = joined.unwrap_or_else(unread);
    let reachable = reachable.map_or_else(unread, Some);
    let opened = match &reachable {
        Some(reachable) => {
            let opened = reachable.open_guilds(db, session).await;
            opened.unwrap_or_else(|error| unread(error.into()))
        }
        None => Vec::new(),
    };
    let others = || {
        let is_opened = |id: &str| opened.iter().any(|guild| guild.id == id);
        joined.iter().filter(move |guild| !is_opened(&guild.id))
    };

    let mut servers: Vec<Server> = opened
        .iter()
        .map(|guild| server_of(guild.id, guild.name, guild.icon))
        .collect();
    servers.extend(others().map(|guild| server_of(&guild.id, &guild.name, guild.icon.as_deref())));
    let shown = wanted.or_else(|| servers.first().map(|server| server.id.as_str()));
    let mut groups = ServerGroup::among(&opened, shown);
    groups.extend(others().map(|guild| ServerGroup::of_member(guild, shown)));
    for group in &mut groups {
        group.stay_on(PATH);
    }
    Mine {
        opened: opened.len(),
        servers,
        groups,
        is_unread,
    }
}

/// Nothing, when the servers can't be read: the page shows without them.
fn unread<T: Default>(failure: Failure) -> T {
    let status = failure.into_response().status();
    tracing::warn!(%status, "serveurs du membre illisibles pour son Wrapped");
    T::default()
}

fn server_of(id: &str, name: &str, icon: Option<&str>) -> Server {
    Server {
        id: id.to_string(),
        name: name.to_string(),
        icon_url: image_url("icons", id, icon),
    }
}
