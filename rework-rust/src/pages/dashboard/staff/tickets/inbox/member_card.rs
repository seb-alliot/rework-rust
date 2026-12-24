//! The member who opened the ticket: their roles, sanctions and other tickets.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    DISCORD_IMAGES, Reader,
    bot_answers::{ListAnswer, MemberCase, Sanction, ServerTag, SummaryAnswer},
    properties::OTHERS,
    wording::{default_avatar, full_day, status_label},
};
use base::settings::SETTINGS;
use page_planning::clock::short_day;
use pages_core::dashboard::shared::{
    page::{
        member_visit::Visit,
        page_links::{link_to, server_sheet},
    },
    people::boost_badges::BoostBadge,
    writing::translated_texts::{text, text_with},
};

const ROLES_SHOWN: usize = 12;

#[derive(Serialize)]
pub(super) struct Member {
    banner: Option<String>,
    color: String,
    pub(super) avatar: String,
    has_left: bool,
    grade: Option<String>,
    pub(super) name: String,
    tag: Option<ServerTag>,
    boost: Option<BoostBadge>,
    handle: String,
    signals: Vec<(String, String)>,
    joined: String,
    created: String,
    roles_title: String,
    roles: Vec<(String, String)>,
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
struct Other {
    title: String,
    status: String,
    is_active: bool,
    date: String,
    link: String,
    opens_new: bool,
    action: String,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn member_of(
    visit: &Visit,
    reader: &Reader<'_>,
    zone: &Tz,
    user_id: &str,
    fallback: &str,
    current: &str,
    case: Option<MemberCase>,
    summary: Option<SummaryAnswer>,
    others: Option<ListAnswer>,
    list: &str,
) -> Member {
    let guild = visit.guild_id();
    let case = case.unwrap_or_default();
    let profile = case.profile.as_ref();
    let name = profile
        .and_then(|profile| {
            [
                profile.display_name.as_deref(),
                profile.global_name.as_deref(),
                profile.username.as_deref(),
            ]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
        })
        .map(str::to_string)
        .or_else(|| (!fallback.is_empty()).then(|| fallback.to_string()))
        .unwrap_or_else(|| text("mb_member_fallback"));
    let banner = profile
        .and_then(|profile| profile.banner_url.clone())
        .filter(|url| url.starts_with(DISCORD_IMAGES));
    let color = profile
        .and_then(|profile| profile.accent_color)
        .map(|color| format!("#{color:06x}"))
        .unwrap_or_else(|| "var(--primary-color)".to_string());
    let day_of =
        |at: Option<DateTime<Utc>>| at.map_or_else(|| "—".to_string(), |at| full_day(&at, zone));
    let sanctions: Vec<&Sanction> = case
        .sanctions
        .iter()
        .filter(|sanction| sanction.archived_at.is_none())
        .collect();
    let record = (!sanctions.is_empty()).then(|| {
        let mut counts = [0i64; 4];
        for sanction in &sanctions {
            let at = match sanction.kind.as_str() {
                "WARN" => 0,
                "TIMEOUT" => 1,
                "KICK" => 2,
                _ => 3,
            };
            counts[at] += 1;
        }
        Record {
            counts: counts
                .into_iter()
                .zip(["tmp_warn", "tmp_timeout", "tmp_kick", "tmp_ban"])
                .map(|(count, label)| (count, text(label)))
                .collect(),
            recent: sanctions
                .iter()
                .take(3)
                .map(|sanction| {
                    let label = match sanction.kind.as_str() {
                        "WARN" => text("tmp_warn"),
                        "TIMEOUT" => text("tmp_timeout"),
                        "KICK" => text("tmp_kick"),
                        "TEMP_BAN" | "BAN" | "SOFTBAN" => text("tmp_ban"),
                        other => other.to_string(),
                    };
                    (label, day_of(sanction.created_at), sanction.reason.clone())
                })
                .collect(),
        }
    });
    let summary = summary.map(|answer| answer.summary);
    let others = others
        .map(|answer| answer.tickets)
        .unwrap_or_default()
        .into_iter()
        .filter(|other| other.id != current)
        .take(OTHERS)
        .map(|other| {
            let is_active = matches!(other.status.as_str(), "OPEN" | "CLAIMED");
            let transcript = (!is_active)
                .then_some(other.transcript_id.as_ref())
                .flatten()
                .map(|id| format!("{}/transcripts/{id}", SETTINGS.dashboard_url));
            Other {
                title: [other.reason.as_deref(), other.ticket_type_label.as_deref()]
                    .into_iter()
                    .flatten()
                    .find(|part| !part.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("@{}", other.username)),
                status: status_label(&other.status),
                is_active,
                date: other
                    .created_at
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
        })
        .collect();
    let roles_shown = case
        .roles
        .iter()
        .take(ROLES_SHOWN)
        .map(|role| {
            let color = role
                .color
                .clone()
                .filter(|color| !color.is_empty() && color != "#000000")
                .unwrap_or_else(|| "var(--outline-variant)".to_string());
            (role.name.clone(), color)
        })
        .collect();
    Member {
        banner,
        color,
        avatar: profile
            .and_then(|profile| profile.avatar_url.clone())
            .filter(|url| url.starts_with(DISCORD_IMAGES))
            .unwrap_or_else(|| default_avatar(user_id)),
        has_left: profile.is_some_and(|profile| !profile.is_on_server),
        grade: profile
            .and_then(|profile| profile.staff_grade.clone())
            .filter(|grade| !grade.is_empty()),
        name,
        tag: case.server_tag.map(|tag| ServerTag {
            sheet: server_sheet(guild, &tag.guild_id),
            badge_url: tag.badge_url.filter(|url| url.starts_with(DISCORD_IMAGES)),
            ..tag
        }),
        boost: case
            .boost
            .and_then(|boost| boost.boosting_since)
            .map(BoostBadge::since),
        handle: {
            let account = profile
                .and_then(|profile| profile.username.clone())
                .unwrap_or_else(|| user_id.to_string());
            match profile
                .and_then(|profile| profile.pronouns.as_deref())
                .filter(|pronouns| !pronouns.is_empty())
            {
                Some(pronouns) => format!("@{account} · {pronouns}"),
                None => format!("@{account}"),
            }
        },
        signals: summary
            .as_ref()
            .map(|summary| {
                summary
                    .signals
                    .iter()
                    .take(4)
                    .map(|signal| {
                        let tone = match signal.tone.as_str() {
                            "danger" => "danger",
                            "warning" => "warning",
                            _ => "info",
                        };
                        (signal.label.clone(), tone.to_string())
                    })
                    .collect()
            })
            .unwrap_or_default(),
        joined: day_of(profile.and_then(|profile| profile.guild_joined_at)),
        created: day_of(profile.and_then(|profile| profile.account_created_at)),
        roles_title: text_with("mp_roles", &[("count", &case.roles.len().to_string())]),
        roles: roles_shown,
        more_roles: (case.roles.len() > ROLES_SHOWN)
            .then(|| format!("+{}", case.roles.len() - ROLES_SHOWN)),
        record,
        support: summary.as_ref().map(|summary| {
            (
                text_with(
                    "tmp_tickets",
                    &[("count", &summary.support.tickets.to_string())],
                ),
                summary.support.average_rating.map(|rating| {
                    text_with("mp_tickets_rating", &[("rating", &format!("{rating}"))])
                }),
            )
        }),
        others,
        note: profile
            .and_then(|profile| profile.moderator_note.clone())
            .filter(|note| !note.is_empty()),
        file: reader
            .sees_members
            .then(|| link_to(guild, &format!("/members/{user_id}"))),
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
