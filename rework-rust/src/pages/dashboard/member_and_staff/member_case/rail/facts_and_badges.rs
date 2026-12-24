//! What the column says of the member.
use runique::prelude::*;

use crate::member_case::{Case, said::time_since};
use page_member_sheet::case_file::ChannelMessages;
use pages_core::dashboard::shared::{
    page::page_links::{channel_sheet, server_sheet},
    people::{
        identity_card::{Badge, CardFact},
        initial_avatars::{DISCORD_IMAGES, own_avatar},
    },
    writing::{local_dates::relative, translated_texts::text},
};

pub(super) const SUSPECTED: i64 = 30;

pub(super) const ACTIVE_SANCTION: i64 = 25;

pub(super) const PAST_SANCTION: i64 = 10;

pub(super) const LINKED_ACCOUNT: i64 = 15;

/// How long the member is on the server, in days, and what they are called.
pub(super) const SENIORITY: [(i64, &str); 4] = [
    (365, "mcm_seniority_veteran"),
    (180, "mcm_seniority_old"),
    (30, "mcm_seniority_regular"),
    (7, "mcm_seniority_recent"),
];

#[derive(Serialize)]
pub struct Tag {
    text: String,
    badge_url: String,
    pub server: String,
    /// Of the server it comes from.
    sheet: Option<String>,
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

pub(super) fn presence_of(status: Option<&str>) -> String {
    let status = status.map(str::to_lowercase);
    text(match status.as_deref() {
        Some("left") => "mcm_presence_left",
        Some("online") => "mcm_presence_online",
        Some("idle") => "mcm_presence_idle",
        Some("dnd") => "mcm_presence_dnd",
        _ => "mcm_presence_offline",
    })
}

pub(super) fn facts(case: &Case<'_>, busiest: Option<&ChannelMessages>) -> Vec<CardFact> {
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

pub(super) fn badges(case: &Case<'_>) -> Vec<Badge> {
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
