//! `/wrapped`: the year of the member on a server, the server's, their other
//! servers', the staff's and Kotbo's. A member without a dashboard has theirs too,
//! so there is no menu around it. Its script reads each Wrapped at
//! `/api/user/wrapped/…` when it is played: the bot computes it then.
mod routes;
mod said;
mod texts;

pub use routes::routes;
use std::sync::Arc;

use runique::{
    axum::{extract::Request, http::Uri},
    prelude::*,
};

pub use self::{said::OWN_SAID, texts::OWN_TEXTS};
use base_auth::{session::Session, signed_in::SignedIn};
use base_discord::server_content::server;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    entrance::turned_away,
    layout::page_frame::{ServerGroup, image_url},
    rendered,
};
use frontend::link_preview;
use guild_core::user::{views::Reachable, wrapped::guild_status};
use page_server_public_pages::wrapped::{SAID, TEXTS};
use tools::{
    answers::route_answers::{path_with, read_answer},
    page::page_links::home_of,
    writing::{kept_texts::kept_lists, translated_texts::Texts},
};

const TEMPLATE: &str = "pages/my_wrapped.html";
const PATH: &str = "/wrapped";

/// `?guild=`: the server whose Wrapped is shown.
#[derive(Deserialize)]
pub struct Asked {
    guild: Option<String>,
}

/// What `/api/user/wrapped/guilds/{guild_id}/status` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    available: bool,
    open: bool,
    public_from: String,
    /// `full`, `small` or `none`.
    route: String,
}

#[derive(Clone, Serialize)]
struct Server {
    id: String,
    name: String,
    icon_url: Option<String>,
}

/// A Wrapped to play besides the member's.
#[derive(Serialize)]
struct Cover {
    id: &'static str,
    title: &'static str,
    accent: &'static str,
    is_locked: bool,
    /// Shown by the script, once it knows that the member is in the staff.
    is_waiting: bool,
}

/// What `pages/my_wrapped.html` shows, named `wrapped` as the import map expects.
#[derive(Serialize)]
struct MyWrapped {
    /// `open`, `locked`, `unavailable`, `unread` or `no_server`.
    state: &'static str,
    /// Whether the server says enough for more than one screen.
    is_small: bool,
    public_from: String,
    server: Option<Server>,
    /// The servers whose dashboard the member opens.
    servers: Vec<Server>,
    /// The same as they are picked, a staff's one under its own.
    groups: Vec<ServerGroup>,
    covers: Vec<Cover>,
    /// The dashboard, or the member's own space.
    back: String,
    has_dashboard: bool,
    sees_staff: bool,
    user_id: String,
    username: String,
    avatar_url: Option<String>,
    said: &'static Texts,
    text: &'static Texts,
}

pub async fn my_wrapped(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
    uri: Uri,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => request,
    };
    let session = match member {
        Ok(SignedIn(session)) => session,
        Err(refusal) => return turned_away(refusal, &uri),
    };
    // Without their servers, what is asked still shows.
    let wanted = asked.guild.filter(|id| is_discord_id(id));
    let opened = open_to(&engine, &session, wanted.as_deref()).await;
    let (servers, groups) = opened.unwrap_or_else(|failure| {
        let status = failure.into_response().status();
        tracing::warn!(%status, "serveurs du membre illisibles pour son Wrapped");
        Default::default()
    });
    let guild_id = wanted.or_else(|| servers.first().map(|server| server.id.clone()));
    let status = match &guild_id {
        Some(id) => status_of(&engine, &session, id).await,
        None => None,
    };
    let listed = servers
        .iter()
        .find(|server| Some(&server.id) == guild_id.as_ref());
    let sees_staff = listed.is_some();
    let server = match (listed, guild_id) {
        (Some(server), _) => Some(server.clone()),
        (None, Some(id)) => Some(unlisted(id, status.is_some()).await),
        (None, None) => None,
    };

    let state = state_of(server.is_some(), status.as_ref());
    let (route, public_from) = status
        .map(|status| (status.route, status.public_from))
        .unwrap_or_default();
    let is_small = route == "small";
    let page = MyWrapped {
        state,
        is_small,
        public_from,
        covers: wrapped_covers(state, is_small, sees_staff),
        back: match &server {
            Some(server) if sees_staff => home_of(&server.id),
            _ => "/".to_string(),
        },
        server,
        has_dashboard: !servers.is_empty(),
        servers,
        groups,
        sees_staff,
        avatar_url: image_url("avatars", &session.user_id, session.avatar.as_deref()),
        user_id: session.user_id.clone(),
        username: session.username.clone(),
        said: kept_lists(&[SAID, OWN_SAID]),
        text: kept_lists(&[TEXTS, OWN_TEXTS]),
    };
    rendered(request, TEMPLATE, "wrapped", &page).await
}

async fn open_to(
    engine: &AEngine,
    session: &Session,
    wanted: Option<&str>,
) -> Result<(Vec<Server>, Vec<ServerGroup>), Failure> {
    let reachable = Reachable::ask(&engine.db, session, false).await?;
    let guilds = reachable.open_guilds(&engine.db, session).await?;
    let servers: Vec<Server> = guilds
        .iter()
        .map(|guild| Server {
            id: guild.id.to_string(),
            name: guild.name.to_string(),
            icon_url: image_url("icons", guild.id, guild.icon),
        })
        .collect();
    let shown = wanted.or_else(|| servers.first().map(|server| server.id.as_str()));
    let mut groups = ServerGroup::among(&guilds, shown);
    for group in &mut groups {
        group.stay_on(PATH);
    }
    Ok((servers, groups))
}

async fn status_of(engine: &AEngine, session: &Arc<Session>, guild_id: &str) -> Option<Status> {
    read_answer(async {
        let path = path_with("guild_id", guild_id)?;
        guild_status(
            Extension(engine.clone()),
            SignedIn(Arc::clone(session)),
            path,
        )
        .await
    })
    .await
}

/// A server whose dashboard is closed to the member. Named once the status
/// showed that they are on it.
async fn unlisted(id: String, is_member: bool) -> Server {
    let known = if is_member {
        server::server(&id).await.ok()
    } else {
        None
    };
    let known = known.as_deref().and_then(Option::as_ref);
    Server {
        name: known.map(|known| known.name.clone()).unwrap_or_default(),
        icon_url: known.and_then(|known| image_url("icons", &id, known.icon.as_deref())),
        id,
    }
}

fn state_of(has_server: bool, status: Option<&Status>) -> &'static str {
    match status {
        _ if !has_server => "no_server",
        None => "unread",
        Some(status) if !status.open => "locked",
        Some(status) if status.available && status.route != "none" => "open",
        Some(_) => "unavailable",
    }
}

/// Kotbo's year is open to everyone, and the member's other servers don't depend
/// on this one.
fn wrapped_covers(state: &str, is_small: bool, sees_staff: bool) -> Vec<Cover> {
    let is_locked = state == "locked";
    let is_told = is_locked || state == "open";
    let cover = |id, title, accent| Cover {
        id,
        title,
        accent,
        is_locked,
        is_waiting: false,
    };
    let mut covers = Vec::new();
    if is_locked || (is_told && !is_small) {
        covers.push(cover("server", "wr_pick_server", "green"));
    }
    covers.push(cover("global", "wr_pick_global", "blue"));
    if is_told && sees_staff {
        covers.push(Cover {
            is_waiting: !is_locked,
            ..cover("staff", "wr_pick_staff", "orange")
        });
    }
    covers.push(Cover {
        is_locked: false,
        ..cover("trailer", "wr_pick_trailer", "violet")
    });
    covers
}
