//! What is around every page of the dashboard: the menu, the servers, the
//! member's account.
mod bot_answers;
mod page_texts;
mod servers;

use runique::{
    chrono::TimeDelta,
    prelude::{serde_json, *},
};

use crate::layout::{
    counted_page::CountedPage,
    in_place_pages::in_place_pages,
    parent_page::ParentPage,
    phone::PhoneBar,
    side_menu::{Menu, Reader, page_over},
};
use base_web::response::Failure;
use bot_answers::Member;
use guild_core::{
    access::InGuild,
    notifications::unread::unread,
    user::{access, views::Reachable},
};
use guild_setup as setup;
use guild_state as state;
use page_texts::TEXTS;
use servers::{Paired, Servers};
use tools::{
    forms::htmx_forms::is_from_htmx,
    page::page_links::{home_of, link_to},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, counted, text, text_with},
    },
};

pub use bot_answers::{AuditEntry, ModuleState, Overview, RulesSettings};
pub use servers::{Server, ServerGroup};

const DISCORD_IMAGES: &str = "https://cdn.discordapp.com";

/// The most unread notifications the bell counts.
const MOST_COUNTED: i64 = 99;

/// What `layouts/dashboard.html` shows.
#[derive(Serialize)]
pub struct Shell {
    pub guild_id: String,
    guild: Server,
    /// Those the member opens, for the pages; the bar shows them as `servers`.
    #[serde(skip)]
    pub guilds: Vec<Server>,
    servers: Vec<ServerGroup>,
    /// Whether there is another one to switch to.
    has_other_servers: bool,
    /// The staff's server from the main one, or the other way.
    paired: Option<Paired>,
    home: String,
    pub menu: Menu,
    /// As saved, those of a closed page too: `sidebar.js` adds to them.
    pub(super) favorites: Vec<String>,
    /// The days left of a free trial, for who sees the billing.
    trial: Option<Trial>,
    inbox: Inbox,
    /// Whether the page asks for what threatens the payment: for who sees the billing.
    payment_alert: bool,
    /// The page this one was opened from, for one the menu doesn't have.
    parent_page: Option<ParentPage>,
    /// What the bars of a phone say of the page.
    phone: PhoneBar,
    /// What the statistics of use count the page as; `None` for one they leave out.
    counted_page: Option<CountedPage>,
    /// The pages opened in the place of this one.
    in_place: &'static [String],
    account: Account,
    text: &'static Texts,
    /// The notifications left to read, by server.
    #[serde(skip)]
    pub unread: HashMap<String, i64>,
}

#[derive(Serialize)]
struct Trial {
    text: String,
    href: String,
}

/// The bell of the top bar.
#[derive(Serialize)]
pub struct Inbox {
    href: String,
    label: String,
    /// `None` when all is read.
    count: Option<String>,
}

#[derive(Serialize)]
struct Account {
    name: String,
    avatar_url: Option<String>,
    /// Their highest role and the server.
    detail: String,
    profile: String,
    space: String,
    settings: String,
    menu_label: String,
}

impl Shell {
    pub fn server_name(&self) -> &str {
        &self.guild.name
    }

    pub fn member_name(&self) -> &str {
        &self.account.name
    }

    /// Switching servers then stays on `page`, which isn't in the dashboard.
    pub fn stay_on(&mut self, page: &str) {
        for group in &mut self.servers {
            group.stay_on(page);
        }
    }
}

/// The shell of the page `path`, with the state it is made from; `None` for a
/// server the database doesn't know.
///
/// On the heap: every page waits for it, and would otherwise carry its 60 KB.
pub async fn load(
    engine: &AEngine,
    member: &InGuild,
    path: &str,
) -> Result<Option<(Shell, Overview)>, Failure> {
    Box::pin(read_shell(engine, member, path)).await
}

/// What the bot knows of the server, and the shell of the page `path` for a browser: a
/// part of it, which htmx asks for, does without, and none of it is read.
pub async fn load_asked(
    engine: &AEngine,
    member: &InGuild,
    path: &str,
    headers: &HeaderMap,
) -> Result<Option<(Option<Shell>, Overview)>, Failure> {
    if !is_from_htmx(headers) {
        let loaded = load(engine, member, path).await?;
        return Ok(loaded.map(|(shell, state)| (Some(shell), state)));
    }
    let state = load_state(engine, member).await?;
    Ok(state.map(|state| (None, state)))
}

/// What the bot knows of the server alone, for what is never shown in the shell.
pub async fn load_state(engine: &AEngine, member: &InGuild) -> Result<Option<Overview>, Failure> {
    let state = state::overview(&engine.db, member).await?;
    Ok(state.map(serde_json::from_value).transpose()?)
}

async fn read_shell(
    engine: &AEngine,
    member: &InGuild,
    path: &str,
) -> Result<Option<(Shell, Overview)>, Failure> {
    let (id, session) = (member.guild_id.as_str(), &member.session);
    let guilds = async {
        let reachable = Reachable::ask(&engine.db, session, false).await?;
        let guilds = reachable.open_guilds(&engine.db, session).await?;
        Ok::<_, Failure>(Servers::among(&guilds, id))
    };
    let rest = async {
        let read = tokio::try_join!(
            state::overview(&engine.db, member),
            setup::is_done(&engine.db, id),
            unread(&engine.db, &session.user_id),
            access::is_bot_admin(&engine.db, &session.user_id),
        );
        read.map_err(Failure::from)
    };
    let (servers, (state, setup_done, unread, is_bot_admin)) = tokio::try_join!(guilds, rest)?;
    let Some(state) = state else {
        return Ok(None);
    };
    let state: Overview = serde_json::from_value(state)?;

    let menu = Reader {
        guild_id: id,
        path,
        state: &state,
        is_admin: member.access.can_manage_settings(),
        is_bot_admin,
        sees_billing: servers.sees_billing,
        setup_done,
    }
    .menu();
    let guild = servers
        .here
        .unwrap_or_else(|| Server::unlisted(id, &state.guild_name));
    let trial = trial_text(state.trial_ends_at)
        .filter(|_| servers.sees_billing)
        .map(|text| Trial {
            text,
            href: link_to(id, "/billing"),
        });
    let parent_page = ParentPage::of(id, path);
    let page = page_over(path);
    let shell = Shell {
        guild_id: id.to_string(),
        phone: PhoneBar::of(path, parent_page.as_ref(), page),
        account: Account {
            name: session.username.clone(),
            avatar_url: image_url("avatars", &session.user_id, session.avatar.as_deref()),
            detail: match state.member.as_ref().and_then(Member::highest_role) {
                Some(role) => format!("{role} · {}", guild.name),
                None => guild.name.clone(),
            },
            profile: link_to(id, &format!("/profile/{}", session.user_id)),
            space: link_to(id, "/me"),
            settings: link_to(id, "/userSettings"),
            menu_label: text_with("nbx_open_profile_named", &[("name", &session.username)]),
        },
        guild,
        servers: servers.groups,
        has_other_servers: servers.list.len() > 1,
        guilds: servers.list,
        paired: servers.paired,
        home: home_of(id),
        menu,
        favorites: state.sidebar_favorites.clone(),
        trial,
        payment_alert: servers.sees_billing,
        parent_page,
        counted_page: page.map(CountedPage::of),
        in_place: in_place_pages(),
        inbox: Inbox::of(id, unread.values().sum()),
        text: kept_texts(TEXTS),
        unread,
    };
    Ok(Some((shell, state)))
}

impl Inbox {
    pub fn of(guild_id: &str, unread: i64) -> Self {
        Self {
            href: link_to(guild_id, "/notifications"),
            label: match unread {
                0 => text("nav_inbox"),
                _ => counted(unread, "home_notifications_one", "home_notifications_count"),
            },
            count: match unread {
                0 => None,
                1..=MOST_COUNTED => Some(unread.to_string()),
                _ => Some(format!("{MOST_COUNTED}+")),
            },
        }
    }
}

/// `None` without a trial, or once it is over.
fn trial_text(ends_at: Option<DateTime<Utc>>) -> Option<String> {
    let left = ends_at? - Utc::now();
    if left < TimeDelta::zero() {
        return None;
    }
    let days = left.num_days() + 1;
    Some(if days <= 1 {
        text("nav_trial_last_day")
    } else {
        text_with("nav_trial_days_left", &[("n", &days.to_string())])
    })
}

/// The image `hash` of a server (`icons`) or a member (`avatars`); an animated
/// one starts with `a_`.
pub fn image_url(kind: &str, id: &str, hash: Option<&str>) -> Option<String> {
    let hash = hash.map(str::trim).filter(|hash| !hash.is_empty())?;
    let extension = if hash.starts_with("a_") { "gif" } else { "png" };
    Some(format!("{DISCORD_IMAGES}/{kind}/{id}/{hash}.{extension}"))
}
