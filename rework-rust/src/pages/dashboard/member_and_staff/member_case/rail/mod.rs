//! The column of the file: who it is about, what may be done to them, how risky
//! they are and where they write.
mod actions;
mod facts_and_badges;

use runique::prelude::*;

use super::Case;
use dashboard_frame::people::identity_card::{Badge, CardFact, Picture};
use facts_and_badges::{
    ACTIVE_SANCTION, LINKED_ACCOUNT, PAST_SANCTION, SENIORITY, SUSPECTED, badges, facts,
    presence_of,
};
use page_member_sheet::case_file::ChannelMessages;
use tools::{
    page::{
        page_links::{channel_sheet, link_to},
        transcript_window::Proposed,
    },
    people::{
        boost_badges::BoostBadge,
        initial_avatars::{DISCORD_IMAGES, color_of, initial_of, own_avatar},
    },
    writing::translated_texts::text,
};

pub use actions::Action;
pub use facts_and_badges::{Tag, server_tag};

const SOME_RISK: i64 = 30;

const HIGH_RISK: i64 = 70;

const TOP_CHANNELS: usize = 3;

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
    /// The window that transcribes their logs, for who may.
    transcripts: Option<String>,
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
        let access = case.visit.member.access;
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
            transcripts: case.state.may_transcribe(access).then(|| {
                let member = Some((case.id, case.name));
                let proposed = Proposed {
                    member,
                    ..Proposed::default()
                };
                proposed.address(case.visit.guild_id())
            }),
            layout: access
                .can_manage_settings()
                .then(|| link_to(case.visit.guild_id(), "/management/fiche-membre")),
        }
    }
}

fn busiest(channels: &[ChannelMessages]) -> Vec<&ChannelMessages> {
    let mut sorted: Vec<_> = channels.iter().collect();
    sorted.sort_by_key(|channel| std::cmp::Reverse(channel.count));
    sorted.truncate(TOP_CHANNELS);
    sorted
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
        let age = joined.map_or(runique::chrono::Duration::zero(), |date| Utc::now() - date);
        let seniority = SENIORITY
            .iter()
            .find(|(days, _)| age > runique::chrono::Duration::days(*days))
            .map_or("mcm_seniority_newcomer", |(_, name)| *name);
        Self {
            score,
            seniority: text(seniority),
            tone,
            label: text(label),
        }
    }
}
