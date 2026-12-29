//! The sheet of a member, by its sections.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{MESSAGES, PROFILE, RELATIONS, SECTIONS, SUMMARY};
use crate::{
    activity::{self, Chip, Curve, Relations, RiskCard, Statistics, Summary, tiles},
    case_file::{CaseFile, LinkedAccount},
    climate::ClimateCard,
    identity::{Attributes, Identity},
    key_dates::ShownDate,
    timeline::Timeline,
};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use server_analytics_frame::drawing::member_curve;
use tools::{
    figures::{measures::PageTab, tiles::KpiTile},
    writing::translated_texts::text,
};

#[derive(Serialize)]
pub(super) struct Sheet {
    identity: Identity,
    may_moderate: bool,
    /// The detailed file; a tab goes after it.
    case: String,
    note: Option<String>,
    risk: Option<RiskCard>,
    signals: Vec<Chip>,
    sections: Vec<PageTab>,
    /// One of the five, by the section.
    summary: Option<SummarySection>,
    /// Where their messages are looked for.
    messages: Option<String>,
    timeline: Option<Timeline>,
    relations: Option<RelationsSection>,
    attributes: Option<Attributes>,
}

#[derive(Serialize)]
struct SummarySection {
    tiles: Vec<KpiTile>,
    key_dates: Vec<ShownDate>,
    curve: Option<Curve>,
    climate: Option<ClimateCard>,
}

#[derive(Serialize)]
struct RelationsSection {
    /// `None` when the statistics can't be read.
    talks: Option<Relations>,
    linked: Vec<ShownAccount>,
}

#[derive(Serialize)]
struct ShownAccount {
    member: ShownMember,
    status: String,
}

pub(super) fn sections(
    reads_messages: bool,
) -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    SECTIONS
        .iter()
        .filter(move |(id, _)| *id != MESSAGES || reads_messages)
}

/// What is read of whom, and by whom.
pub(super) struct Read<'a> {
    pub(super) user_id: &'a str,
    pub(super) guild_id: &'a str,
    /// The address of the sheet, without its section.
    pub(super) here: &'a str,
    pub(super) section: &'static str,
    pub(super) reads_messages: bool,
    pub(super) may_moderate: bool,
    pub(super) files: &'a MemberFiles<'a>,
    pub(super) zone: &'a Tz,
}

impl Sheet {
    pub(super) fn of(
        mut file: CaseFile,
        answer: activity::Answer,
        timeline: Option<Timeline>,
        curve: member_curve::Asked,
        read: &Read<'_>,
    ) -> Self {
        let Read { here, section, .. } = *read;
        let statistics = answer.insights.as_ref();
        let summary = answer.summary.as_ref();
        Self {
            identity: Identity::of(read.user_id, &file, read.guild_id, read.zone),
            may_moderate: read.may_moderate,
            case: format!("{here}/case"),
            risk: statistics.map(Statistics::risk_card),
            signals: summary.map(Summary::chips).unwrap_or_default(),
            sections: sections(read.reads_messages)
                .map(|(id, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: format!("{here}?section={id}"),
                    active: *id == section,
                })
                .collect(),
            timeline,
            messages: (section == MESSAGES).then(|| format!("{here}/messages")),
            relations: (section == RELATIONS).then(|| RelationsSection {
                talks: statistics.map(|known| known.relations(read.guild_id, read.files)),
                linked: file
                    .linked_accounts
                    .iter()
                    .map(|account| shown_account(account, read.files))
                    .collect(),
            }),
            attributes: (section == PROFILE).then(|| Attributes::of(&file)),
            summary: if section == SUMMARY {
                let profile = file.profile.as_ref();
                let recorded = profile.map_or(0, |profile| profile.message_count);
                Some(SummarySection {
                    curve: statistics.map(|known| known.curve(curve, here)),
                    key_dates: summary
                        .map(|summary| summary.key_dates(read.zone))
                        .unwrap_or_default(),
                    climate: answer.climate.map(|climate| climate.card(read.zone)),
                    tiles: tiles(answer.summary, statistics, recorded),
                })
            } else {
                None
            },
            note: file
                .profile
                .as_mut()
                .and_then(|profile| profile.moderator_note.take())
                .filter(|note| !note.is_empty()),
        }
    }
}

fn shown_account(account: &LinkedAccount, files: &MemberFiles<'_>) -> ShownAccount {
    ShownAccount {
        member: files.show(
            &account.user_id,
            account.user_tag.as_deref(),
            account.avatar_url.as_deref(),
        ),
        status: text(if account.status == "VALIDATED" {
            "mp_linked_validated"
        } else {
            "mp_linked_pending"
        }),
    }
}
