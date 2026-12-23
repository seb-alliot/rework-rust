//! The column of the file: who it is about, what may be done to them, how risky
//! they are and where they write.
use runique::prelude::*;

use super::{Case, said::time_since};
use crate::pages::dashboard::{
    moderation::member_sheet::case_file::ChannelMessages,
    shared::{
        boost_badges::BoostBadge,
        initial_avatars::{DISCORD_IMAGES, color_of, initial_of, own_avatar},
        local_dates::{LocalDate, relative},
        page_links::{channel_sheet, link_to, server_sheet},
        translated_texts::{text, text_with},
    },
};

const SUSPECTED: i64 = 30;
const ACTIVE_SANCTION: i64 = 25;
const PAST_SANCTION: i64 = 10;
const LINKED_ACCOUNT: i64 = 15;
const SOME_RISK: i64 = 30;
const HIGH_RISK: i64 = 70;
const TOP_CHANNELS: usize = 3;
/// How long the member is on the server, in days, and what they are called.
const SENIORITY: [(i64, &str); 4] = [
    (365, "mcm_seniority_veteran"),
    (180, "mcm_seniority_old"),
    (30, "mcm_seniority_regular"),
    (7, "mcm_seniority_recent"),
];

#[derive(Serialize)]
pub struct Rail {
    /// As `components/data/identity_card.html` takes them.
    handle: String,
    banner_url: String,
    pictures: Vec<Picture>,
    facts: Vec<CardFact>,
    badges: Vec<Badge>,
    server_tag: Option<Tag>,
    boost: Option<BoostBadge>,
    verification: AskedVerification,
    risk: Risk,
    channels: Vec<ShownChannel>,
    /// Where the tabs are ordered, for an administrator.
    layout: Option<String>,
}

#[derive(Serialize)]
struct Picture {
    src: Option<String>,
    alt: String,
    href: Option<String>,
    initial: String,
    color: &'static str,
}

#[derive(Serialize)]
struct CardFact {
    label: String,
    value: String,
    date: Option<LocalDate>,
    href: Option<String>,
    image_url: Option<String>,
}

#[derive(Serialize)]
struct Badge {
    label: String,
    tone: &'static str,
    icon: &'static str,
}

#[derive(Serialize)]
pub struct Tag {
    text: String,
    badge_url: String,
    pub server: String,
    /// Of the server it comes from.
    sheet: Option<String>,
}

/// The button that asks them to verify themselves.
#[derive(Serialize)]
struct AskedVerification {
    /// Why it can't be asked now.
    refused: Option<String>,
    /// The last time it was.
    last: Option<String>,
}

#[derive(Serialize)]
struct Risk {
    score: i64,
    seniority: String,
    tone: &'static str,
    label: String,
}

#[derive(Serialize)]
struct ShownChannel {
    name: String,
    sheet: Option<String>,
    count: i64,
    percent: i64,
}

impl Rail {
    pub fn of(case: &Case<'_>) -> Self {
        let profile = case.profile();
        let username = profile.and_then(|profile| profile.username.as_deref());
        let presence = profile.and_then(|profile| profile.presence_status.as_deref());
        let handle = [
            Some(format!("@{}", username.unwrap_or(case.id))),
            Some(presence_of(presence)),
            profile
                .and_then(|profile| profile.pronouns.clone())
                .filter(|pronouns| !pronouns.is_empty()),
        ];
        let channels = busiest(&case.file.messages_by_channel);
        let written = profile.map_or(0, |profile| profile.message_count);
        let written = if written == 0 { 1 } else { written };
        Self {
            handle: handle.into_iter().flatten().collect::<Vec<_>>().join(" · "),
            banner_url: profile
                .and_then(|profile| profile.banner_url.clone())
                .filter(|url| url.starts_with(DISCORD_IMAGES))
                .unwrap_or_default(),
            pictures: vec![Picture {
                src: own_avatar(profile.and_then(|profile| profile.avatar_url.as_deref())),
                alt: text("mcm_avatar_alt"),
                href: None,
                initial: initial_of(case.name),
                color: color_of(case.id),
            }],
            facts: facts(case, channels.first().copied()),
            badges: badges(case),
            server_tag: server_tag(case),
            boost: case
                .file
                .boost
                .as_ref()
                .and_then(|boost| boost.boosting_since)
                .map(BoostBadge::since),
            verification: AskedVerification::of(case),
            risk: Risk::of(case),
            channels: channels
                .iter()
                .map(|channel| ShownChannel {
                    sheet: channel_sheet(case.visit.guild_id(), &channel.channel_id),
                    name: channel.channel_name.clone(),
                    count: channel.count,
                    percent: (channel.count as f64 / written as f64 * 100.0).round() as i64,
                })
                .collect(),
            layout: case
                .visit
                .member
                .access
                .can_manage_settings()
                .then(|| link_to(case.visit.guild_id(), "/management/fiche-membre")),
        }
    }
}

pub fn server_tag(case: &Case<'_>) -> Option<Tag> {
    let tag = case.file.server_tag.as_ref()?;
    (!tag.tag.is_empty()).then(|| Tag {
        sheet: server_sheet(case.visit.guild_id(), &tag.guild_id),
        text: tag.tag.clone(),
        badge_url: tag
            .badge_url
            .clone()
            .filter(|url| url.starts_with(DISCORD_IMAGES))
            .unwrap_or_default(),
        server: tag.server_name.clone().unwrap_or_default(),
    })
}

fn busiest(channels: &[ChannelMessages]) -> Vec<&ChannelMessages> {
    let mut sorted: Vec<_> = channels.iter().collect();
    sorted.sort_by_key(|channel| std::cmp::Reverse(channel.count));
    sorted.truncate(TOP_CHANNELS);
    sorted
}

fn presence_of(status: Option<&str>) -> String {
    let status = status.map(str::to_lowercase);
    text(match status.as_deref() {
        Some("left") => "mcm_presence_left",
        Some("online") => "mcm_presence_online",
        Some("idle") => "mcm_presence_idle",
        Some("dnd") => "mcm_presence_dnd",
        _ => "mcm_presence_offline",
    })
}

fn facts(case: &Case<'_>, busiest: Option<&ChannelMessages>) -> Vec<CardFact> {
    let fact = |label: &str, value: String| CardFact {
        label: text(label),
        value,
        date: None,
        href: None,
        image_url: None,
    };
    let profile = case.profile();
    let joined = profile.and_then(|profile| profile.guild_joined_at.as_ref());
    let created = profile.and_then(|profile| profile.account_created_at.as_ref());
    let seen = profile.and_then(|profile| profile.last_seen_at.as_ref());
    let mut facts = vec![
        fact("mcm_server_presence", time_since(joined, case.zone)),
        fact("mcm_account_age", time_since(created, case.zone)),
        CardFact {
            date: Some(relative(seen, case.zone)),
            ..fact("mcm_last_pass", String::new())
        },
    ];
    if let Some(invite) = &case.file.invite {
        if let Some(tag) = invite.inviter_tag.as_ref().filter(|tag| !tag.is_empty()) {
            facts.push(CardFact {
                href: invite.inviter_id.as_deref().map(|id| case.case_of(id)),
                image_url: own_avatar(invite.inviter_avatar_url.as_deref()),
                ..fact("mcm_invited_by", tag.clone())
            });
        }
        if let Some(code) = invite.code.as_ref().filter(|code| !code.is_empty()) {
            facts.push(CardFact {
                href: Some(case.sheet_of_invite(code)),
                ..fact("mcm_invite_code", code.clone())
            });
        }
    }
    if let Some(channel) = busiest {
        facts.push(CardFact {
            href: channel_sheet(case.visit.guild_id(), &channel.channel_id),
            ..fact("fiche_top_channel", format!("#{}", channel.channel_name))
        });
    }
    facts
}

fn badges(case: &Case<'_>) -> Vec<Badge> {
    let badge = |label: String, tone, icon| Badge { label, tone, icon };
    let profile = case.profile();
    let grade = profile.and_then(|profile| profile.staff_grade.clone());
    let verified = &case.file.verifications;
    [
        grade
            .filter(|grade| !grade.is_empty())
            .map(|grade| badge(grade, "primary", "star")),
        profile
            .is_some_and(|profile| profile.is_tutor)
            .then(|| badge(text("mcm_tutor_badge"), "primary", "user-check")),
        profile
            .is_some_and(|profile| profile.is_bot)
            .then(|| badge("Bot".to_string(), "neutral", "")),
        if verified.has_pending {
            Some(badge(text("mcm_verif_badge_pending"), "warning", "clock"))
        } else {
            verified
                .last_verified_at
                .is_some()
                .then(|| badge(text("mcm_verif_badge_done"), "success", "check-circle"))
        },
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl AskedVerification {
    fn of(case: &Case<'_>) -> Self {
        let known = &case.file.verifications;
        let is_too_soon = known.cooldown_until.is_some_and(|end| end > Utc::now());
        Self {
            refused: if known.has_pending {
                Some(text("mcm_verif_already_pending"))
            } else {
                is_too_soon.then(|| text("mcm_verif_cooldown"))
            },
            last: known.last_requested_at.map(|date| date.to_rfc3339()),
        }
    }
}

impl Risk {
    fn of(case: &Case<'_>) -> Self {
        let file = case.file;
        let is_suspected =
            file.is_suspected || case.profile().is_some_and(|profile| profile.is_suspected);
        let sanctions = file.sanctions.iter().map(|sanction| {
            if sanction.status == "ACTIVE" {
                ACTIVE_SANCTION
            } else {
                PAST_SANCTION
            }
        });
        let score = if is_suspected { SUSPECTED } else { 0 }
            + sanctions.sum::<i64>()
            + file.linked_accounts.len() as i64 * LINKED_ACCOUNT;
        let score = score.min(100);
        let (tone, label) = match score {
            ..SOME_RISK => ("success", "mcm_risk_low"),
            SOME_RISK..HIGH_RISK => ("warning", "mcm_risk_high"),
            _ => ("danger", "mcm_risk_critical"),
        };
        let joined = case.profile().and_then(|profile| profile.guild_joined_at);
        let age = joined.map_or(chrono::Duration::zero(), |date| Utc::now() - date);
        let seniority = SENIORITY
            .iter()
            .find(|(days, _)| age > chrono::Duration::days(*days))
            .map_or("mcm_seniority_newcomer", |(_, name)| *name);
        Self {
            score,
            seniority: text(seniority),
            tone,
            label: text(label),
        }
    }
}

/// The dialog of the four sanctions, as `member_case.js` fills it.
#[derive(Serialize)]
pub struct Action {
    /// What the bot calls it; `segmented` picks it.
    value: &'static str,
    label: String,
    icon: &'static str,
    /// Of its button.
    is_danger: bool,
    /// The title of the dialog.
    asks: String,
    /// `{reason}` and `{duration}` are written by the script.
    about: String,
    done: String,
    unrecorded: String,
}

impl Action {
    pub fn all(name: &str) -> Vec<Self> {
        [
            (
                "WARN",
                "mcm_action_warn",
                "alert-triangle",
                ("mcm_confirm_warn_title", "mcm_confirm_warn_desc"),
            ),
            (
                "TIMEOUT",
                "mcm_action_exclude",
                "clock",
                ("mcm_confirm_timeout_title", "mcm_confirm_timeout_desc"),
            ),
            (
                "KICK",
                "mcm_action_kick",
                "log-out",
                ("mcm_confirm_kick_title", "mcm_confirm_kick_desc"),
            ),
            (
                "BAN",
                "mcm_action_ban",
                "gavel",
                ("mcm_confirm_ban_title", "mcm_confirm_ban_desc"),
            ),
        ]
        .into_iter()
        .map(|(value, label, icon, (asks, about))| Self {
            value,
            label: text(label),
            icon,
            is_danger: matches!(value, "KICK" | "BAN"),
            asks: text_with(asks, &[("name", name)]),
            about: text(about),
            done: text_with("mcm_action_done", &[("action", value)]),
            unrecorded: text_with("mcm_action_record_failed", &[("action", value)]),
        })
        .collect()
    }
}
