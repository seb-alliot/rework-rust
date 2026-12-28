//! The servers of the member, and what is left to read in each.
use runique::prelude::*;

use super::PATH;
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame::{self, Inbox, Shell},
    visit::member_visit::Visit,
};
use guild_core::{notifications::unread::unread, user::views::Reachable};
use tools::forms::htmx_forms::is_from_htmx;

pub(super) struct MemberServers {
    pub(super) guild_id: String,
    /// The identifiers and the names, by name.
    pub(super) opened: Vec<(String, String)>,
    pub(super) unread: HashMap<String, i64>,
}

impl MemberServers {
    pub(super) fn left_to_read(&self) -> i64 {
        self.unread.values().sum()
    }

    /// The bell of the top bar, with these.
    pub(super) fn bell(&self) -> Inbox {
        Inbox::of(&self.guild_id, self.left_to_read())
    }
}

/// These, with what is around the page for a browser: htmx does without. `None` for a
/// server the database doesn't know.
pub(super) async fn read_servers(
    engine: &AEngine,
    visit: &Visit,
    headers: &HeaderMap,
) -> Result<Option<(Option<Shell>, MemberServers)>, Failure> {
    let guild_id = visit.guild_id().to_string();
    if is_from_htmx(headers) {
        let (db, session) = (&engine.db, &visit.member.session);
        let opened = async {
            let reachable = Reachable::ask(db, session, false).await?;
            let guilds = reachable.open_guilds(db, session).await?.into_iter();
            let opened = guilds.map(|guild| (guild.id.to_string(), guild.name.to_string()));
            Ok::<Vec<_>, Failure>(opened.collect())
        };
        let unread = async { unread(db, &session.user_id).await.map_err(Failure::from) };
        let (opened, unread) = tokio::try_join!(opened, unread)?;
        let servers = MemberServers {
            guild_id,
            opened,
            unread,
        };
        return Ok(Some((None, servers)));
    }
    let shell = page_frame::load(engine, &visit.member, PATH).await?;
    Ok(shell.map(|(shell, _)| {
        let guilds = shell.guilds.iter();
        let servers = MemberServers {
            guild_id,
            opened: guilds
                .map(|guild| (guild.id.clone(), guild.name.clone()))
                .collect(),
            unread: shell.unread.clone(),
        };
        (Some(shell), servers)
    }))
}
