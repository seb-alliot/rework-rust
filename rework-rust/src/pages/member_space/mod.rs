//! `/me`: the member's own space, whatever they may do on the servers: their
//! public profile, birthdays, tournaments, tickets, the card of `/rank` and the
//! sites they write for. No menu around it; the dashboard's bar is above for
//! who has a server to go back to. The script reads the lists at
//! `/api/user/me/…`.
mod texts;

use std::time::Duration;

use runique::{
    axum::{extract::Request, http::Uri},
    prelude::*,
};

use crate::{
    auth::{session::Session, signed_in::SignedIn},
    bot::relay::read_from_bot,
    common::response::Failure,
    guild::access::{self, Access, InGuild},
    pages::{
        dashboard::{
            community::site::reasons::reasons,
            general::profile::{rank_card::RankCard, saved::RankCardAnswer},
            layout::page_frame::{self, Shell},
            shared::{
                initial_avatars::{color_of, initial_of},
                translated_texts::{Texts, texts},
            },
            turned_away,
        },
        rendered,
    },
    user::views::Reachable,
};

const TEMPLATE: &str = "pages/member_space.html";
const PATH: &str = "/me";
/// Past it, the card shows as unavailable.
const BOT_PATIENCE: Duration = Duration::from_secs(4);
const LONGEST_BIO: usize = 500;

/// What the script says.
const SAID: &[&str] = &[
    "common_error",
    "e1_tickets_status_archived",
    "e1_tickets_status_claimed",
    "e1_tickets_status_closed",
    "e1_tickets_status_open",
    "e1_tickets_status_pending",
    "e1_tickets_status_rejected",
    "me_bday_day",
    "me_bday_month",
    "me_bday_removed",
    "me_load_error",
    "me_save_error",
    "me_saved",
    "me_trn_in_play",
    "me_trn_placement",
    "me_trn_record",
    "me_trn_registered",
    "me_trn_title",
    "me_trn_totals",
    "save_failed",
    "ste_err_generic",
    "ste_status_changes",
    "ste_status_draft",
    "ste_status_published",
    "ste_untitled_article",
    "ste_untitled_wiki",
    "toast_reply_sent",
];

/// `?guild=`: the server the bar above names.
#[derive(Deserialize)]
pub struct Asked {
    guild: Option<String>,
}

/// What `pages/member_space.html` shows.
#[derive(Serialize)]
struct MemberSpace {
    user_id: String,
    username: String,
    avatar_url: Option<String>,
    initial: String,
    color: &'static str,
    /// Whether a server's dashboard is open to them.
    has_dashboard: bool,
    /// The bar above; `None` without a server.
    shell: Option<Shell>,
    /// The servers whose dashboard they open: a site's page is edited there.
    open_guilds: Vec<String>,
    longest_bio: usize,
    rank_card: RankCard,
    /// Why a page of a site isn't created.
    site_reasons: String,
    said: Texts,
    text: Texts,
}

pub async fn member_space(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
    uri: Uri,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    let SignedIn(session) = match member {
        Ok(member) => member,
        Err(refusal) => return turned_away(refusal, &uri),
    };
    let (parts, body) = request.into_parts();
    let user_id = session.user_id.clone();
    let username = session.username.clone();
    let avatar_url = session.avatar.as_ref().map(|avatar| {
        let kind = if avatar.starts_with("a_") {
            "gif"
        } else {
            "png"
        };
        format!("https://cdn.discordapp.com/avatars/{user_id}/{avatar}.{kind}?size=256")
    });

    let card = read_from_bot::<RankCardAnswer>(&parts, "/api/user/rank-card");
    let (servers, card) = tokio::join!(
        servers_of(&engine, session, asked.guild.as_deref(), PATH),
        tokio::time::timeout(BOT_PATIENCE, card),
    );
    // Discord doesn't answer: the space of someone without a server is still
    // worth showing.
    let Servers { open, mut shell } = servers.unwrap_or_else(|failure| {
        let status = failure.into_response().status();
        tracing::warn!(%status, "serveurs du membre illisibles pour son espace");
        Servers::default()
    });
    if let Some(shell) = &mut shell {
        shell.stay_on(PATH);
    }

    let page = MemberSpace {
        initial: initial_of(&username),
        color: color_of(&user_id),
        user_id,
        username,
        avatar_url,
        has_dashboard: !open.is_empty(),
        shell,
        open_guilds: open,
        longest_bio: LONGEST_BIO,
        rank_card: RankCard::of(card.ok().and_then(Result::ok)),
        site_reasons: reasons(),
        said: texts(SAID),
        text: texts(texts::TEXTS),
    };
    let request = Request::from_parts(parts, body);
    rendered(request, TEMPLATE, "space", &page).await
}

#[derive(Default)]
pub(super) struct Servers {
    /// The ids of those whose dashboard the member opens.
    pub open: Vec<String>,
    pub shell: Option<Shell>,
}

/// The servers of the member, and the bar of `asked`, else of the first one,
/// over the page `path`.
pub(super) async fn servers_of(
    engine: &AEngine,
    session: Session,
    asked: Option<&str>,
    path: &str,
) -> Result<Servers, Failure> {
    let reachable = Reachable::ask(&engine.db, &session, false).await?;
    let guilds = reachable.open_guilds(&engine.db, &session).await?;
    let open: Vec<String> = guilds.iter().map(|guild| guild.id.to_string()).collect();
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
