//! `/admin/users`: the servers a person is on, as `admin/UserSearch.svelte`.
//! `?q=`: who is searched, which the bot writes to the journal.
use runique::prelude::*;

use administration_frame::{
    console::Console,
    figures::{ZONE, discord_image},
    visit::Visit,
};
use tools::{
    page::page_links::query_of,
    writing::{
        kept_texts::kept_texts,
        local_dates::{DatedText, LocalDate, Written},
        translated_texts::{Texts, counted, text, text_with},
    },
};

const TEMPLATE: &str = "pages/administration/user_search.html";
const PATH: &str = "/admin/users";
const API: &str = "/api/admin/users/search";

const TEXTS: &[&str] = &[
    "cns_bot",
    "cns_find",
    "cns_find_none_yet",
    "cns_search_clear",
    "cns_usr_kotbo_gone",
    "cns_usr_none",
    "cns_usr_none_about",
    "cns_usr_none_yet_about",
    "cns_usr_ph",
    "cns_usr_present",
    "cns_usr_truncated",
];

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    q: String,
}

#[derive(Deserialize)]
struct Found {
    truncated: bool,
    users: Vec<FoundUser>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FoundUser {
    user_id: String,
    username: Option<String>,
    global_name: Option<String>,
    avatar_url: Option<String>,
    is_bot: bool,
    guilds: Vec<FoundServer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FoundServer {
    id: String,
    name: Option<String>,
    icon: Option<String>,
    display_name: Option<String>,
    joined_at: Option<DateTime<Utc>>,
    left_at: Option<DateTime<Utc>>,
    last_seen_at: DateTime<Utc>,
    present: bool,
}

/// What `pages/administration/user_search.html` shows.
#[derive(Serialize)]
struct UserSearch {
    asked: String,
    /// Why the search gave nothing.
    failure: Option<String>,
    /// `None` before any search.
    people: Option<Vec<Person>>,
    is_truncated: bool,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Person {
    id: String,
    name: String,
    username: Option<String>,
    avatar: Option<String>,
    is_bot: bool,
    count: String,
    servers: Vec<Server>,
}

#[derive(Serialize)]
struct Server {
    id: String,
    name: String,
    icon: Option<String>,
    /// Their nickname there, then when they came and were last seen.
    known: Vec<DatedText>,
    left: Option<DatedText>,
    is_present: bool,
}

pub async fn user_search(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let asked = asked.q.trim().to_string();
    let found = if asked.is_empty() {
        None
    } else {
        let address = format!("{API}{}", query_of(&[("q", &asked)]));
        Some(visit.ask_bot_or_say::<Found>(&address).await)
    };
    let (found, failure) = match found {
        Some(Ok(found)) => (Some(found), None),
        Some(Err(why)) => (None, Some(why)),
        None => (None, None),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_usr_desc"));
    let page = UserSearch {
        asked,
        failure,
        is_truncated: found.as_ref().is_some_and(|found| found.truncated),
        people: found.map(|found| found.users.into_iter().map(Person::of).collect()),
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "search", &page).await
}

impl Person {
    fn of(user: FoundUser) -> Self {
        let name = user.global_name.or_else(|| user.username.clone());
        Self {
            name: name.unwrap_or_else(|| text("d7_unknown")),
            username: user.username,
            avatar: discord_image(user.avatar_url.as_deref()),
            is_bot: user.is_bot,
            count: counted(
                user.guilds.len() as i64,
                "cns_usr_servers_one",
                "cns_usr_servers_many",
            ),
            servers: user.guilds.into_iter().map(Server::of).collect(),
            id: user.user_id,
        }
    }
}

impl Server {
    fn of(server: FoundServer) -> Self {
        let day = |date: &DateTime<Utc>| LocalDate::of(date, Written::Day, &ZONE);
        let nickname = server.display_name.filter(|name| !name.is_empty());
        let nickname = nickname.map(|name| {
            let said = text_with("cns_usr_nickname", &[("name", &name)]);
            DatedText::alone(LocalDate::said(said))
        });
        let joined = server.joined_at.as_ref();
        let joined = joined.map(|date| DatedText::of("cns_usr_joined", day(date)));
        let seen = DatedText::of("cns_usr_seen", day(&server.last_seen_at));
        let left = server.left_at.as_ref();
        Self {
            name: server
                .name
                .unwrap_or_else(|| text_with("cns_server_named", &[("id", &server.id)])),
            icon: discord_image(server.icon.as_deref()),
            known: [nickname, joined, Some(seen)]
                .into_iter()
                .flatten()
                .collect(),
            left: left.map(|date| DatedText::of("cns_usr_left", day(date))),
            is_present: server.present,
            id: server.id,
        }
    }
}
