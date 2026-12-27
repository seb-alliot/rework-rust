//! The tab « Résumé »: the figures, where the member comes from, their roles, their
//! last messages and logs, their Discord profile.
use std::cmp::Reverse;

use runique::prelude::*;

use crate::member_case::{
    Case,
    said::{Fact, day, lasting, time_since},
};
use named_members::logged_messages::mentioned;
use page_member_sheet::case_file::Role;
use tools::{
    discord::discord_text::{Piece, pieces_naming},
    people::initial_avatars::DISCORD_IMAGES,
    writing::{
        local_dates::{DatedText, LocalDate, relative},
        translated_texts::{number, text, text_with},
    },
};

const MOST_ROLES: usize = 12;
const MOST_PERMISSIONS: usize = 4;
const LAST_MESSAGES: usize = 3;
const LAST_LOGS: usize = 4;
/// The color Discord gives to a role without one.
const NO_COLOR: &str = "#000000";

#[derive(Serialize)]
pub struct SummaryTab {
    joined_for: String,
    joined: DatedText,
    account_age: String,
    created: DatedText,
    messages: String,
    voice: String,
    sanctions: usize,
    active_sanctions: String,
    has_active_sanctions: bool,
    origin: Origin,
    last_seen: LocalDate,
    roles: Roles,
    /// Those after the first ones.
    more_roles: usize,
    permissions: String,
    last_messages: Vec<LastMessage>,
    last_logs: Vec<LastLog>,
    profile: Vec<Fact>,
    banner_url: Option<String>,
    accent: Option<Accent>,
}

/// Who invited the member, and with what.
#[derive(Serialize)]
pub struct Origin {
    inviter: Option<Inviter>,
    code: Option<Code>,
}

#[derive(Serialize)]
struct Inviter {
    name: String,
    avatar_url: Option<String>,
    href: Option<String>,
}

#[derive(Serialize)]
pub struct Code {
    code: String,
    href: String,
}

#[derive(Serialize)]
pub struct Roles {
    title: String,
    shown: Vec<ShownRole>,
}

#[derive(Serialize)]
struct ShownRole {
    name: String,
    color: String,
}

#[derive(Serialize)]
struct LastMessage {
    channel: String,
    date: LocalDate,
    content: Vec<Piece>,
}

#[derive(Serialize)]
struct LastLog {
    action: String,
    module: String,
    date: LocalDate,
}

#[derive(Serialize)]
struct Accent {
    color: String,
    label: String,
}

impl SummaryTab {
    pub async fn of(case: &Case<'_>) -> Self {
        let (file, zone) = (case.file, case.zone);
        let profile = case.profile();
        let joined = profile.and_then(|profile| profile.guild_joined_at.as_ref());
        let created = profile.and_then(|profile| profile.account_created_at.as_ref());
        let active = file
            .sanctions
            .iter()
            .filter(|sanction| sanction.status == "ACTIVE")
            .count();
        let channels = file.messages_by_channel.iter();
        let mut recent: Vec<_> = channels
            .flat_map(|channel| &channel.recent_messages)
            .collect();
        recent.sort_by_key(|message| Reverse(message.date));
        recent.truncate(LAST_MESSAGES);
        let written: Vec<&str> = recent
            .iter()
            .map(|message| message.content.as_str())
            .collect();
        let named = if recent.is_empty() {
            HashMap::new()
        } else {
            mentioned(case.visit, &written).await
        };
        let permissions = &file.effective_permissions;
        let read = |of: fn(&crate::member_case::Profile) -> Option<&String>| {
            profile.and_then(of).map(String::as_str)
        };
        Self {
            joined_for: time_since(joined, zone),
            joined: DatedText::of("mcm_joined_on", day(joined, zone)),
            account_age: time_since(created, zone),
            created: DatedText::of("mcm_created_on", day(created, zone)),
            messages: number(profile.map_or(0, |profile| profile.message_count)),
            voice: lasting(profile.map_or(0, |profile| profile.voice_time_seconds)),
            sanctions: file.sanctions.len(),
            active_sanctions: text_with("mcm_active_sanctions", &[("count", &active.to_string())]),
            has_active_sanctions: active > 0,
            origin: Origin::of(case),
            last_seen: relative(
                profile.and_then(|profile| profile.last_seen_at.as_ref()),
                zone,
            ),
            roles: Roles::of(&file.roles, MOST_ROLES),
            more_roles: file.roles.len().saturating_sub(MOST_ROLES),
            permissions: permissions
                .iter()
                .take(MOST_PERMISSIONS)
                .cloned()
                .collect::<Vec<_>>()
                .join(" · "),
            last_messages: recent
                .into_iter()
                .map(|message| LastMessage {
                    channel: message.channel_name.clone(),
                    date: relative(Some(&message.date), zone),
                    content: pieces_naming(&message.content, &named),
                })
                .collect(),
            last_logs: file
                .logs
                .iter()
                .take(LAST_LOGS)
                .map(|log| LastLog {
                    action: log.action.clone(),
                    module: log.module.clone(),
                    date: relative(Some(&log.date), zone),
                })
                .collect(),
            profile: vec![
                Fact::new("mcm_username", username(case)),
                Fact::or(
                    "mcm_global_name",
                    read(|profile| profile.global_name.as_ref()),
                    "mcm_unknown",
                ),
                Fact::or(
                    "mcm_server_display",
                    read(|profile| profile.display_name.as_ref()),
                    "mcm_unknown",
                ),
                Fact::language("mcm_language", read(|profile| profile.locale.as_ref())),
                Fact::or(
                    "mcm_pronouns",
                    read(|profile| profile.pronouns.as_ref()),
                    "mcm_not_specified_plural",
                ),
            ],
            banner_url: profile
                .and_then(|profile| profile.banner_url.clone())
                .filter(|url| url.starts_with(DISCORD_IMAGES)),
            accent: profile
                .and_then(|profile| profile.accent_color)
                .filter(|color| *color != 0)
                .map(|color| {
                    let hex = format!("{color:06x}");
                    Accent {
                        label: text_with("mcm_accent_color", &[("hex", &hex)]),
                        color: format!("#{hex}"),
                    }
                }),
        }
    }
}

pub fn username(case: &Case<'_>) -> String {
    let name = case.profile().and_then(|profile| profile.username.clone());
    format!("@{}", name.unwrap_or_else(|| text("mcm_unknown")))
}

impl Origin {
    pub fn of(case: &Case<'_>) -> Self {
        let invite = case.file.invite.as_ref();
        let tag = invite
            .and_then(|invite| invite.inviter_tag.as_ref())
            .filter(|tag| !tag.is_empty());
        let code = invite
            .and_then(|invite| invite.code.as_deref())
            .filter(|code| !code.is_empty());
        Self {
            inviter: tag.map(|tag| {
                let id = invite.and_then(|invite| invite.inviter_id.as_deref());
                let avatar = invite.and_then(|invite| invite.inviter_avatar_url.clone());
                Inviter {
                    name: format!("@{tag}"),
                    avatar_url: avatar.filter(|url| url.starts_with(DISCORD_IMAGES)),
                    href: id.map(|id| case.case_of(id)),
                }
            }),
            code: code.map(|code| Code::of(case, code)),
        }
    }
}

impl Code {
    pub fn of(case: &Case<'_>, code: &str) -> Self {
        Self {
            href: case.sheet_of_invite(code),
            code: code.to_string(),
        }
    }
}

impl Roles {
    pub fn of(roles: &[Role], most: usize) -> Self {
        Self {
            title: text_with("mcm_roles_count", &[("count", &roles.len().to_string())]),
            shown: roles
                .iter()
                .take(most)
                .map(|role| ShownRole {
                    name: role.name.clone(),
                    color: role
                        .color
                        .clone()
                        .filter(|color| !color.is_empty() && color != NO_COLOR)
                        .unwrap_or_else(|| "var(--outline-variant)".to_string()),
                })
                .collect(),
        }
    }
}
