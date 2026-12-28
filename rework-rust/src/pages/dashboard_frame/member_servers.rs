//! The servers of a member and the dashboard's bar, for the pages without its menu.
use std::sync::Arc;

use runique::prelude::*;

use base_auth::session::Session;
use base_web::response::Failure;
use guild_core::{
    access::{self, Access, InGuild},
    user::views::Reachable,
};

use crate::layout::page_frame::{self, Shell};

#[derive(Default)]
pub struct Servers {
    /// The ids of those whose dashboard the member opens.
    pub open: Vec<String>,
    pub shell: Option<Shell>,
}

/// The ids of the servers whose dashboard the member opens.
pub async fn open_servers(engine: &AEngine, session: &Session) -> Result<Vec<String>, Failure> {
    let reachable = Reachable::ask(&engine.db, session, false).await?;
    let guilds = reachable.open_guilds(&engine.db, session).await?;
    Ok(guilds.iter().map(|guild| guild.id.to_string()).collect())
}

/// The servers of the member, and the bar of `asked`, else of the first one,
/// over the page `path`.
pub async fn servers_of(
    engine: &AEngine,
    session: Arc<Session>,
    asked: Option<&str>,
    path: &str,
) -> Result<Servers, Failure> {
    let open = open_servers(engine, &session).await?;
    let picked = open.iter().find(|id| Some(id.as_str()) == asked);
    let Some(guild_id) = picked.or(open.first()).cloned() else {
        return Ok(Servers::default());
    };
    let access = access::of_member(&engine.db, &guild_id, &session.user_id).await?;
    let member = InGuild {
        // Nothing for who administers the bot from outside the server: the bar
        // only names it.
        access: access.unwrap_or(Access::Viewer),
        guild_id,
        session,
    };
    let shell = page_frame::load(engine, &member, path)
        .await?
        .map(|(shell, _)| shell);
    Ok(Servers { open, shell })
}
