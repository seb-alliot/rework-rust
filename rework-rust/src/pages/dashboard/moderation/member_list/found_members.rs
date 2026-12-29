//! The members found.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{PATH, asked::Search};
use tools::{
    page::page_links::link_to,
    writing::translated_texts::{ago, day, number, text, text_with},
};

/// Older than that, a date says more than "45 days ago".
const RECENT_DAYS: i64 = 30;

/// `/members/search`, as `guild_members::directory::search` answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) members: Vec<Member>,
    pub(super) total_found: i64,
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
    guild_joined_at: Option<DateTime<Utc>>,
    /// Nothing for who has none.
    #[serde(default)]
    moderation: Moderation,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Moderation {
    active_sanctions: i64,
    recent_warns: i64,
    has_note: bool,
}

/// What the script keeps of a member picked, and writes in the file it exports.
#[derive(Serialize)]
struct Picked {
    id: String,
    username: Option<String>,
    name: Option<String>,
    joined: Option<DateTime<Utc>>,
    seen: Option<DateTime<Utc>>,
    messages: i64,
}

/// What the moderation has to say of them, without opening their sheet.
#[derive(Serialize)]
struct Mark {
    icon: &'static str,
    tone: &'static str,
    short: String,
    label: String,
}

impl Moderation {
    fn marks(&self) -> Vec<Mark> {
        let counted = |count: i64, icon, tone, short: &str, label: &str| {
            let count = count.to_string();
            Mark {
                icon,
                tone,
                short: text_with(short, &[("count", &count)]),
                label: text_with(label, &[("count", &count)]),
            }
        };
        let mut marks = Vec::new();
        if self.active_sanctions > 0 {
            let (short, label) = ("mb_marker_active_short", "mb_marker_active");
            marks.push(counted(
                self.active_sanctions,
                "gavel",
                "danger",
                short,
                label,
            ));
        }
        if self.recent_warns > 0 {
            let (short, label) = ("mb_marker_warns_short", "mb_marker_warns");
            marks.push(counted(
                self.recent_warns,
                "alert-triangle",
                "warning",
                short,
                label,
            ));
        }
        if self.has_note {
            marks.push(Mark {
                icon: "file-text",
                tone: "neutral",
                short: String::new(),
                label: text("mb_marker_note"),
            });
        }
        marks
    }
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
    marks: Vec<Mark>,
    picked: Picked,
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
        let picked = Picked {
            id: member.id.clone(),
            username: member.username.clone(),
            name: member.display_name.clone(),
            joined: member.guild_joined_at,
            seen: member.last_seen_at,
            messages: member.message_count,
        };
        Self {
            marks: member.moderation.marks(),
            picked,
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
