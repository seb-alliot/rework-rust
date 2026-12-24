//! The members found.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{PATH, asked::Search};
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::translated_texts::{ago, day, number, text, text_with},
};

/// Older than that, a date says more than "45 days ago".
const RECENT_DAYS: i64 = 30;

/// `/members/search`, as `guild::members::search` answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) members: Vec<Member>,
    total_found: i64,
    total_pages: u32,
    on_server_count: i64,
    left_count: i64,
    bot_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Member {
    id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    is_bot: bool,
    last_seen_at: Option<DateTime<Utc>>,
    message_count: i64,
    is_on_server: bool,
    presence_status: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Found {
    summary: String,
    pub(super) members: Vec<Card>,
    count: String,
    /// `2 / 7`; `None` for a single page.
    position: Option<String>,
    previous: Option<String>,
    next: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Card {
    pub(super) name: String,
    username: String,
    avatar_url: Option<String>,
    is_bot: bool,
    has_left: bool,
    status: &'static str,
    last_seen: String,
    messages: String,
    href: String,
}

impl Found {
    pub(super) fn of(answer: Answer, search: &Search, guild_id: &str, zone: &Tz) -> Self {
        let pages = answer.total_pages.max(1);
        let page = search.page.min(pages);
        let summary = [
            text_with(
                "mb_stat_online",
                &[("count", &number(answer.on_server_count))],
            ),
            text_with("mb_stat_left", &[("count", &number(answer.left_count))]),
            match answer.bot_count {
                1 => text("mb_stat_bots_one"),
                count => text_with("mb_stat_bots", &[("count", &number(count))]),
            },
        ]
        .join(" · ");
        Self {
            summary,
            count: text_with(
                "mb_pagination_count",
                &[
                    ("shown", &answer.members.len().to_string()),
                    ("total", &number(answer.total_found)),
                ],
            ),
            position: (pages > 1).then(|| format!("{page} / {pages}")),
            previous: (page > 1).then(|| search.page_address(guild_id, page - 1)),
            next: (page < pages).then(|| search.page_address(guild_id, page + 1)),
            members: answer
                .members
                .into_iter()
                .map(|member| Card::of(member, guild_id, zone))
                .collect(),
        }
    }
}

impl Card {
    pub(super) fn of(member: Member, guild_id: &str, zone: &Tz) -> Self {
        let last_seen = match &member.last_seen_at {
            None => text("mb_unknown"),
            Some(at) if (Utc::now() - at).num_days() < RECENT_DAYS => ago(at),
            Some(at) => day(at, zone),
        };
        Self {
            name: member
                .display_name
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| text("mb_no_name")),
            username: member.username.unwrap_or_else(|| member.id.clone()),
            // Anything but Discord's images is refused by the page's policy.
            avatar_url: member
                .avatar_url
                .filter(|url| url.starts_with("https://cdn.discordapp.com/")),
            is_bot: member.is_bot,
            has_left: !member.is_on_server,
            status: match member.presence_status.as_deref() {
                Some("online") => "online",
                Some("idle") => "idle",
                Some("dnd") => "dnd",
                _ => "offline",
            },
            last_seen,
            messages: number(member.message_count),
            href: link_to(guild_id, &format!("{PATH}/{}", member.id)),
        }
    }
}
