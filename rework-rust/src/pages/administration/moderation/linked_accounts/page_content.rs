//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    MANUAL, VALIDATED,
    bot_answers::{Account, Group, Link},
};
use administration_frame::figures::{StillFigure, ZONE, discord_image};
use tools::{
    figures::measures::PageTab,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, counted, number, text_with},
    },
};

/// What `pages/administration/linked_accounts.html` shows.
#[derive(Serialize)]
pub(super) struct LinkedAccounts {
    pub(super) failure: Option<String>,
    pub(super) search: String,
    pub(super) figures: Vec<StillFigure>,
    pub(super) statuses: Vec<PageTab>,
    pub(super) sizes: Vec<PageTab>,
    pub(super) is_truncated: bool,
    pub(super) groups: Vec<GroupLine>,
    pub(super) more: Option<More>,
    pub(super) text: &'static Texts,
}

#[derive(Serialize)]
pub(super) struct More {
    pub(super) href: String,
    pub(super) label: String,
}

#[derive(Serialize)]
pub(super) struct GroupLine {
    pub(super) accounts: Vec<AccountLine>,
    links: Vec<LinkLine>,
    links_title: String,
    count: String,
    servers: String,
    is_pending: bool,
    date: LocalDate,
}

#[derive(Serialize)]
pub(super) struct AccountLine {
    id: String,
    name: String,
    /// `@name`, or nothing.
    handle: String,
    avatar: Option<String>,
    servers: String,
}

#[derive(Serialize)]
struct LinkLine {
    one: String,
    other: String,
    server: String,
    is_manual: bool,
    is_validated: bool,
    reason: Option<String>,
    date: LocalDate,
}

fn servers(count: i64) -> String {
    counted(count, "cns_usr_servers_one", "cns_usr_servers_many")
}

fn day(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::Day, &ZONE)
}

impl GroupLine {
    pub(super) fn of(group: Group) -> Self {
        let links = group.links.len();
        let accounts: Vec<AccountLine> = group.accounts.into_iter().map(AccountLine::of).collect();
        let names: HashMap<&str, &str> = accounts
            .iter()
            .map(|account| (account.id.as_str(), account.name.as_str()))
            .collect();
        Self {
            links_title: text_with("cns_lnk_links", &[("n", &number(links as i64))]),
            links: group
                .links
                .into_iter()
                .map(|link| LinkLine::of(link, &names))
                .collect(),
            count: text_with("cns_lnk_count", &[("n", &number(accounts.len() as i64))]),
            accounts,
            servers: servers(group.guild_count),
            is_pending: group.validated_count < links,
            date: day(&group.last_linked_at),
        }
    }
}

impl AccountLine {
    pub(super) fn of(account: Account) -> Self {
        let handle = account.username.as_ref().map(|name| format!("@{name}"));
        let name = account.name.or(account.username);
        Self {
            name: name.unwrap_or_else(|| account.user_id.clone()),
            handle: handle.unwrap_or_default(),
            avatar: discord_image(account.avatar_url.as_deref()),
            servers: servers(account.guild_count),
            id: account.user_id,
        }
    }
}

impl LinkLine {
    pub(super) fn of(link: Link, names: &HashMap<&str, &str>) -> Self {
        let name_of = |id: String| {
            let known = names.get(id.as_str()).map(|name| (*name).to_string());
            known.unwrap_or(id)
        };
        Self {
            one: name_of(link.user1_id),
            other: name_of(link.user2_id),
            server: link.guild_name,
            is_manual: link.kind == MANUAL,
            is_validated: link.status == VALIDATED,
            reason: link.reason.filter(|reason| !reason.is_empty()),
            date: day(&link.created_at),
        }
    }
}
