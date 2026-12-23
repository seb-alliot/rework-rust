//! Who the sheet is about: the card of its column, their roles and the latest
//! changes of their identity.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    case_file::{CaseFile, PastValue, Profile, Role},
    dates::{NONE, days_ago},
};
use crate::pages::dashboard::shared::{
    boost_badges::BoostBadge,
    initial_avatars::{DISCORD_IMAGES, color_of, initial_of, own_avatar},
    local_dates::{LocalDate, Written},
    page_links::{link_to, server_sheet},
    translated_texts::{text, text_with},
};

const MOST_ROLES: usize = 30;
const LATEST_CHANGES: usize = 4;
/// The color Discord gives to a role without one.
const NO_COLOR: &str = "#000000";
const NO_VALUE: &str = "—";

/// As `components/data/identity_card.html` takes it.
#[derive(Serialize)]
pub struct Identity {
    pub name: String,
    handle: String,
    banner_url: String,
    /// Where the page asks for the banner Discord has now: the bot's answer
    /// shows the one it knew, without waiting for Discord.
    banner_from: String,
    pictures: Vec<Picture>,
    server_tag: Option<Tag>,
    boost: Option<BoostBadge>,
    badges: Vec<Badge>,
    facts: Vec<Fact>,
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
struct Tag {
    text: String,
    badge_url: String,
    /// The sheet of the server it comes from.
    sheet: Option<String>,
}

#[derive(Serialize)]
struct Badge {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
    /// In place of the value, written where the browser is.
    date: Option<LocalDate>,
    href: Option<String>,
    image_url: Option<String>,
}

impl Fact {
    fn new(label: &str, value: String) -> Self {
        Self {
            label: text(label),
            value,
            date: None,
            href: None,
            image_url: None,
        }
    }

    fn day(label: &str, date: Option<&DateTime<Utc>>, zone: &Tz) -> Self {
        Self {
            date: date.map(|date| LocalDate::of(date, Written::Day, zone)),
            ..Self::new(label, NONE.to_string())
        }
    }
}

impl Identity {
    pub fn of(id: &str, file: &CaseFile, guild_id: &str, zone: &Tz) -> Self {
        let profile = file.profile.as_ref();
        let name = profile
            .and_then(Profile::name)
            .map_or_else(|| text("mb_member_fallback"), str::to_string);
        let username = profile.and_then(|profile| profile.username.as_deref());
        let pronouns = profile
            .and_then(|profile| profile.pronouns.as_deref())
            .filter(|pronouns| !pronouns.is_empty());
        let handle = [
            Some(format!("@{}", username.unwrap_or(id))),
            pronouns.map(str::to_string),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
        Self {
            handle,
            banner_url: profile
                .and_then(|profile| profile.banner_url.clone())
                .filter(|url| url.starts_with(DISCORD_IMAGES))
                .unwrap_or_default(),
            banner_from: format!("/api/dashboard/guilds/{guild_id}/members/{id}/banner"),
            pictures: vec![Picture {
                src: own_avatar(profile.and_then(|profile| profile.avatar_url.as_deref())),
                alt: name.clone(),
                href: None,
                initial: initial_of(&name),
                color: color_of(id),
            }],
            server_tag: file
                .server_tag
                .as_ref()
                .filter(|tag| !tag.tag.is_empty())
                .map(|tag| Tag {
                    sheet: server_sheet(guild_id, &tag.guild_id),
                    text: tag.tag.clone(),
                    badge_url: tag
                        .badge_url
                        .clone()
                        .filter(|url| url.starts_with(DISCORD_IMAGES))
                        .unwrap_or_default(),
                }),
            boost: file
                .boost
                .as_ref()
                .and_then(|boost| boost.boosting_since)
                .map(BoostBadge::since),
            badges: badges(file),
            facts: facts(file, guild_id, zone),
            name,
        }
    }
}

fn badges(file: &CaseFile) -> Vec<Badge> {
    let profile = file.profile.as_ref();
    let presence = if profile.is_some_and(|profile| profile.is_on_server) {
        Badge {
            label: text("mp_on_server"),
            tone: "success",
        }
    } else {
        Badge {
            label: text("mp_left"),
            tone: "neutral",
        }
    };
    let bot = profile
        .is_some_and(|profile| profile.is_bot)
        .then(|| Badge {
            label: "Bot".to_string(),
            tone: "neutral",
        });
    let grade = profile
        .and_then(|profile| profile.staff_grade.clone())
        .filter(|grade| !grade.is_empty())
        .map(|label| Badge {
            label,
            tone: "primary",
        });
    [Some(presence), bot, grade].into_iter().flatten().collect()
}

fn facts(file: &CaseFile, guild_id: &str, zone: &Tz) -> Vec<Fact> {
    let profile = file.profile.as_ref();
    let joined = profile.and_then(|profile| profile.guild_joined_at.as_ref());
    let created = profile.and_then(|profile| profile.account_created_at.as_ref());
    let seen = profile.and_then(|profile| {
        let seen = profile.last_seen_at.as_ref();
        seen.or(profile.last_message_at.as_ref())
    });
    let mut facts = vec![
        Fact::day("mp_joined", joined, zone),
        Fact::day("mp_account_created", created, zone),
        Fact::new("mp_last_seen", days_ago(seen)),
    ];
    let Some(invite) = &file.invite else {
        return facts;
    };
    if let Some(tag) = invite.inviter_tag.as_ref().filter(|tag| !tag.is_empty()) {
        facts.push(Fact {
            href: invite
                .inviter_id
                .as_ref()
                .map(|id| link_to(guild_id, &format!("/members/{id}"))),
            image_url: own_avatar(invite.inviter_avatar_url.as_deref()),
            ..Fact::new("mp_invited_by", tag.clone())
        });
    }
    if let Some(code) = invite.code.as_ref().filter(|code| !code.is_empty()) {
        let sheet = format!("/invitations?invite={}", urlencoding::encode(code));
        facts.push(Fact {
            href: Some(link_to(guild_id, &sheet)),
            ..Fact::new("mcm_invite_code", code.clone())
        });
    }
    facts
}

/// The section « Profil » of the sheet.
#[derive(Serialize)]
pub struct Attributes {
    roles_title: String,
    roles: Vec<ShownRole>,
    changes: Vec<Change>,
}

#[derive(Serialize)]
struct ShownRole {
    name: String,
    color: String,
}

#[derive(Serialize)]
struct Change {
    icon: &'static str,
    value: String,
    date: String,
}

impl Attributes {
    pub fn of(file: &CaseFile) -> Self {
        Self {
            roles_title: text_with("mp_roles", &[("count", &file.roles.len().to_string())]),
            roles: file.roles.iter().take(MOST_ROLES).map(shown_role).collect(),
            changes: file
                .history
                .iter()
                .take(LATEST_CHANGES)
                .map(change)
                .collect(),
        }
    }
}

fn shown_role(role: &Role) -> ShownRole {
    ShownRole {
        name: role.name.clone(),
        color: role
            .color
            .clone()
            .filter(|color| !color.is_empty() && color != NO_COLOR)
            .unwrap_or_else(|| "var(--outline-variant)".to_string()),
    }
}

fn change(past: &PastValue) -> Change {
    let value = past.new_value.as_deref().or(past.old_value.as_deref());
    let value = value.unwrap_or(NO_VALUE);
    Change {
        icon: match past.field.as_str() {
            "username" => "user",
            "displayName" => "badge-check",
            "avatar" => "image",
            "bio" => "align-left",
            "tag" => "tag",
            "pronouns" => "heart",
            _ => "pen",
        },
        value: match past.field.as_str() {
            "avatar" => text("mcm_history_avatar"),
            "username" => format!("@{value}"),
            _ => value.to_string(),
        },
        date: days_ago(past.recorded_at.as_ref()),
    }
}
