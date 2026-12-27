//! `/me`: the member's own space, whatever they may do on the servers: their
//! public profile, birthdays, tournaments, tickets, the card of `/rank` and the
//! sites they write for. No menu around it; the dashboard's bar is above for
//! who has a server to go back to. The script reads the lists at
//! `/api/user/me/…`.
mod routes;
mod texts;

pub use routes::routes;
use std::time::Duration;

use runique::{
    axum::{extract::Request, http::Uri},
    prelude::*,
};

use base_auth::signed_in::SignedIn;
use base_bot::relay::read_from_bot;
use dashboard_frame::{
    entrance::turned_away,
    layout::page_frame::Shell,
    member_servers::{Servers, servers_of},
    rendered,
};
use page_profile::{rank_card::RankCard, saved::RankCardAnswer};
use page_site::reasons::reasons;
use tools::{
    people::initial_avatars::{color_of, initial_of},
    writing::{kept_texts::kept_texts, translated_texts::Texts},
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
    said: &'static Texts,
    text: &'static Texts,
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
        said: kept_texts(SAID),
        text: kept_texts(texts::TEXTS),
    };
    let request = Request::from_parts(parts, body);
    rendered(request, TEMPLATE, "space", &page).await
}
