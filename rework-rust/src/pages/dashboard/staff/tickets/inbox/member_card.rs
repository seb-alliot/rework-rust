//! The member who opened the ticket: their roles, sanctions and other tickets.
use std::borrow::Cow;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    DISCORD_IMAGES, Reader,
    bot_answers::{ListAnswer, MemberCase, Role, Row, Sanction, ServerTag, Summary, Support},
    wording::{default_avatar, full_day, status_label},
};
use base_settings::SETTINGS;
use tools::writing::clock::short_day;
use tools::{
    page::page_links::{link_to, server_sheet},
    people::boost_badges::BoostBadge,
    writing::translated_texts::{text, text_with},
};

const ROLES_SHOWN: usize = 12;
const SIGNALS_SHOWN: usize = 4;
const SANCTIONS_SHOWN: usize = 3;
/// How many of their other tickets are shown.
const OTHERS: usize = 6;

#[derive(Serialize)]
pub(super) struct Member {
    banner: Option<String>,
    color: Cow<'static, str>,
    pub(super) avatar: String,
    has_left: bool,
    grade: Option<String>,
    pub(super) name: String,
    tag: Option<ServerTag>,
    boost: Option<BoostBadge>,
    handle: String,
    signals: Vec<(String, &'static str)>,
    joined: String,
    created: String,
    roles_title: String,
    roles: Vec<(String, Cow<'static, str>)>,
    more_roles: Option<String>,
    record: Option<Record>,
    support: Option<(String, Option<String>)>,
    others: Vec<Other>,
    note: Option<String>,
    file: Option<String>,
}

#[derive(Serialize)]
struct Record {
    counts: Vec<(i64, String)>,
    recent: Vec<(String, String, String)>,
}

#[derive(Serialize)]
pub(super) struct Other {
    title: String,
    status: String,
    is_active: bool,
    date: String,
    link: String,
    opens_new: bool,
    action: String,
}

/// `—` when it isn't known.
fn day_of(at: Option<DateTime<Utc>>, zone: &Tz) -> String {
    at.map_or_else(|| "—".to_string(), |at| full_day(&at, zone))
}

/// The sanctions still held against them, `None` without any.
fn record_of(sanctions: Vec<Sanction>, zone: &Tz) -> Option<Record> {
    let mut counts = [0i64; 4];
    let mut recent = Vec::new();
    let held = sanctions
        .into_iter()
        .filter(|sanction| sanction.archived_at.is_none());
    for sanction in held {
        let (at, label) = match sanction.kind.as_str() {
            "WARN" => (0, Some("tmp_warn")),
            "TIMEOUT" => (1, Some("tmp_timeout")),
            "KICK" => (2, Some("tmp_kick")),
            "TEMP_BAN" | "BAN" | "SOFTBAN" => (3, Some("tmp_ban")),
            _ => (3, None),
        };
        counts[at] += 1;
        if recent.len() < SANCTIONS_SHOWN {
            let label = label.map_or(sanction.kind, text);
            recent.push((label, day_of(sanction.created_at, zone), sanction.reason));
        }
    }
    let labels = ["tmp_warn", "tmp_timeout", "tmp_kick", "tmp_ban"];
    let counts = counts.into_iter().zip(labels);
    (!recent.is_empty()).then(|| Record {
        counts: counts.map(|(count, label)| (count, text(label))).collect(),
        recent,
    })
}

/// Their other tickets, without the one `current`. `list`: the address of the list.
pub(super) fn others_of(
    answer: Option<ListAnswer>,
    current: &str,
    zone: &Tz,
    list: &str,
) -> Vec<Other> {
    let tickets = answer.map(|answer| answer.tickets).unwrap_or_default();
    let others = tickets.into_iter().filter(|other| other.id != current);
    let shown = |other: Row| {
        let is_active = matches!(other.status.as_str(), "OPEN" | "CLAIMED");
        let transcript = other.transcript_id.filter(|_| !is_active);
        let transcript =
            transcript.map(|id| format!("{}/transcripts/{id}", SETTINGS.dashboard_url));
        let day = other.created_at;
        Other {
            title: [other.reason, other.ticket_type_label]
                .into_iter()
                .flatten()
                .find(|part| !part.is_empty())
                .unwrap_or_else(|| format!("@{}", other.username)),
            status: status_label(&other.status),
            is_active,
            date: day
                .map(|at| short_day(at.with_timezone(zone).date_naive()))
                .unwrap_or_default(),
            opens_new: transcript.is_some(),
            action: text(if transcript.is_some() {
                "tkt2_transcript"
            } else {
                "tkt2_open"
            }),
            link: transcript.unwrap_or_else(|| {
                let separator = if list.contains('?') { '&' } else { '?' };
                format!("{list}{separator}ticket={}", other.id)
            }),
        }
    };
    others.take(OTHERS).map(shown).collect()
}

/// The first of their roles, each with its color.
fn roles_of(roles: Vec<Role>) -> Vec<(String, Cow<'static, str>)> {
    let shown = roles.into_iter().take(ROLES_SHOWN).map(|role| {
        let color = role
            .color
            .filter(|color| !color.is_empty() && color != "#000000");
        let color = color.map_or("var(--outline-variant)".into(), Cow::Owned);
        (role.name, color)
    });
    shown.collect()
}

fn signals_of(summary: &mut Summary) -> Vec<(String, &'static str)> {
    let signals = std::mem::take(&mut summary.signals).into_iter();
    let toned = signals.take(SIGNALS_SHOWN).map(|signal| {
        let tone = match signal.tone.as_str() {
            "danger" => "danger",
            "warning" => "warning",
            _ => "info",
        };
        (signal.label, tone)
    });
    toned.collect()
}

fn support_of(support: &Support) -> (String, Option<String>) {
    let tickets = support.tickets.to_string();
    let rating = support
        .average_rating
        .map(|rating| text_with("mp_tickets_rating", &[("rating", &rating.to_string())]));
    (text_with("tmp_tickets", &[("count", &tickets)]), rating)
}

impl Member {
    pub(super) fn of(
        reader: &Reader<'_>,
        ticket: &Row,
        case: MemberCase,
        mut summary: Option<Summary>,
        others: Vec<Other>,
    ) -> Self {
        let (guild, zone) = (reader.visit.guild_id(), reader.zone);
        let user_id = ticket.user_id.as_str();
        let has_left = case
            .profile
            .as_ref()
            .is_some_and(|profile| !profile.is_on_server);
        let profile = case.profile.unwrap_or_default();
        let is_image = |url: &String| url.starts_with(DISCORD_IMAGES);
        let is_said = |text: &String| !text.is_empty();
        let account = profile.username.as_deref().unwrap_or(user_id);
        let pronouns = profile.pronouns.as_ref().filter(|text| is_said(text));
        let handle = match pronouns {
            Some(pronouns) => format!("@{account} · {pronouns}"),
            None => format!("@{account}"),
        };
        let role_count = case.roles.len();
        Self {
            banner: profile.banner_url.filter(is_image),
            color: profile.accent_color.map_or_else(
                || "var(--primary-color)".into(),
                |color| format!("#{color:06x}").into(),
            ),
            avatar: profile
                .avatar_url
                .filter(is_image)
                .unwrap_or_else(|| default_avatar(user_id)),
            has_left,
            grade: profile.staff_grade.filter(is_said),
            name: [profile.display_name, profile.global_name, profile.username]
                .into_iter()
                .flatten()
                .find(is_said)
                .or_else(|| Some(ticket.username.clone()).filter(is_said))
                .unwrap_or_else(|| text("mb_member_fallback")),
            tag: case.server_tag.map(|tag| ServerTag {
                sheet: server_sheet(guild, &tag.guild_id),
                badge_url: tag.badge_url.filter(is_image),
                ..tag
            }),
            boost: case
                .boost
                .and_then(|boost| boost.boosting_since)
                .map(BoostBadge::since),
            handle,
            signals: summary.as_mut().map(signals_of).unwrap_or_default(),
            joined: day_of(profile.guild_joined_at, zone),
            created: day_of(profile.account_created_at, zone),
            roles_title: text_with("mp_roles", &[("count", &role_count.to_string())]),
            roles: roles_of(case.roles),
            more_roles: (role_count > ROLES_SHOWN)
                .then(|| format!("+{}", role_count - ROLES_SHOWN)),
            record: record_of(case.sanctions, zone),
            support: summary.map(|summary| support_of(&summary.support)),
            others,
            note: profile.moderator_note.filter(is_said),
            file: reader
                .sees_members
                .then(|| link_to(guild, &format!("/members/{user_id}"))),
        }
    }
}

/// `déc. 2026`, or `Dec 2026`.
pub(super) fn month_and_year(at: &DateTime<Utc>, zone: &Tz) -> String {
    let date = at.with_timezone(zone).date_naive();
    let shown = short_day(date);
    let month = if shown
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_digit())
    {
        shown
            .split_once(' ')
            .map_or(shown.as_str(), |(_, month)| month)
    } else {
        shown
            .split_once(' ')
            .map_or(shown.as_str(), |(month, _)| month)
    };
    format!("{month} {}", date.format("%Y"))
}
