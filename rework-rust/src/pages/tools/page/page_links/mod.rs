//! The addresses of the dashboard's pages.
mod pages_of_server;

use base_writing::format::is_discord_id;
use pages_of_server::{is_known, is_of_server};

/// A member's profile, their id and a tab after it.
const MEMBER_PROFILE: &str = "/profile/";

/// The sheet of a member, their id after it.
const MEMBER_SHEET: &str = "/members/";

/// The sheet of a channel, its id and a tab after it.
const CHANNEL_SHEET: &str = "/analytics/channels/";

/// The sheet of a category of channels, its id and a tab after it.
const CATEGORY_SHEET: &str = "/analytics/categories/";

/// The sheet of a role, its id and a section after it.
const ROLE_SHEET: &str = "/roles/";

/// The sheet of a server, its id and a tab after it.
const SERVER_SHEET: &str = "/analytics/servers/";

/// A doing list, its id after it.
const DOING_LIST: &str = "/doing-lists/";

/// A form's builder, its id after it.
const FORM_BUILDER: &str = "/forms/builder/";

/// The editor of an event, its id after it.
const EVENT_EDITOR: &str = "/events/edit/";

/// The page an event is run from, its id after it.
const EVENT_CONTROL: &str = "/events/control/";

/// The editor of a page of the site, its id after it.
const SITE_PAGE_EDITOR: &str = "/site/edit/";

pub fn home_of(guild_id: &str) -> String {
    format!("/dashboard/{guild_id}")
}

/// The address of the dashboard's page `path` for a server, or of what one of its pages
/// asks for: `/billing/alert`.
pub fn link_to(guild_id: &str, path: &str) -> String {
    let page = path.split(['?', '#']).next().unwrap_or(path);
    if page == "/" {
        return home_of(guild_id);
    }
    if is_known(page) || is_of_server(page) {
        return format!("/dashboard/{guild_id}{path}");
    }
    beside_servers(guild_id, path)
}

/// Whether `path` is that of a page of a server without its server, as the bot writes
/// it in its messages: `/billing`.
pub fn is_without_server(path: &str) -> bool {
    is_of_server(path)
}

/// Whether the page `path` is `parent`, or one under it.
pub fn is_under(path: &str, parent: &str) -> bool {
    path.strip_prefix(parent)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The address of the tab `id` of `page`. The first one is the page itself, as
/// the only one of a page that shows everything at once.
pub fn tab_link(guild_id: &str, page: &str, id: &str) -> String {
    let path = format!("{page}/{id}");
    if is_known(page) && !is_known(&path) {
        return link_to(guild_id, page);
    }
    link_to(guild_id, &path)
}

/// The sheet of a channel; `None` for what isn't the id of one.
pub fn channel_sheet(guild_id: &str, channel_id: &str) -> Option<String> {
    is_discord_id(channel_id).then(|| link_to(guild_id, &format!("{CHANNEL_SHEET}{channel_id}")))
}

/// The sheet of a category of channels; `None` for what isn't the id of one.
pub fn category_sheet(guild_id: &str, category_id: &str) -> Option<String> {
    is_discord_id(category_id).then(|| link_to(guild_id, &format!("{CATEGORY_SHEET}{category_id}")))
}

/// The sheet of a server whose tag, emojis or stickers are seen here; `None` for
/// what isn't the id of one.
pub fn server_sheet(guild_id: &str, server_id: &str) -> Option<String> {
    is_discord_id(server_id).then(|| link_to(guild_id, &format!("{SERVER_SHEET}{server_id}")))
}

/// `?name=value`, without the empty ones; nothing when they all are.
pub fn query_of(values: &[(&str, &str)]) -> String {
    let mut query = String::new();
    for (name, value) in values.iter().filter(|(_, value)| !value.is_empty()) {
        query.push(if query.is_empty() { '?' } else { '&' });
        query.push_str(name);
        query.push('=');
        query.push_str(&runique::urlencoding::encode(value));
    }
    query
}

/// A page that isn't a server's, such as `/me`: `?guild=` says which one it is seen from.
fn beside_servers(guild_id: &str, path: &str) -> String {
    let (page, anchor) = match path.split_once('#') {
        Some((page, anchor)) => (page, format!("#{anchor}")),
        None => (path, String::new()),
    };
    let separator = if page.contains('?') { '&' } else { '?' };
    format!("{page}{separator}guild={guild_id}{anchor}")
}
