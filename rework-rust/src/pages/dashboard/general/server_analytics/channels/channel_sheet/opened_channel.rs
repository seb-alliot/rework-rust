//! The channel opened: the page, its side and its curve.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    ACTIVITY, CONTENT, MODERATION, PEOPLE, PERIODS, PICTURES, SETTINGS, SUMMARY, USUAL_PERIOD,
    days,
    tabs::{ActivityTab, People, Rail, Summary},
};
use crate::channel_sheet::{
    answer::Answer,
    days::Week,
    messages::{Deleted, Posted},
    settings::SettingsTab,
};
use dashboard_frame::{
    people::{
        identity_card::{Badge, CardFact, Picture},
        shown_members::MemberFiles,
    },
    visit::member_visit::Visit,
};
use server_analytics_frame::drawing::{member_curve::ChartCard, sheet_parts::Asked};
use tools::{
    figures::measures::PageTab,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{percent, text, text_with},
    },
};

/// The tabs, by group: the name of the group, then the address and the name of each.
const GROUPS: [(&str, &[(&str, &str)]); 4] = [
    ("chd_tab_summary", &[(SUMMARY, "chd_tab_summary")]),
    (
        "chd_tab_activity",
        &[
            (ACTIVITY, "chd_tab_activity"),
            (PEOPLE, "chd_tab_people"),
            (CONTENT, "chd_tab_content"),
        ],
    ),
    ("chd_tab_moderation", &[(MODERATION, "chd_tab_moderation")]),
    ("chd_tab_config", &[(SETTINGS, "chd_tab_config")]),
];

#[derive(Serialize)]
pub(super) struct Sheet {
    rail: Rail,
    periods: Vec<PageTab>,
    groups: Vec<PageTab>,
    /// Those of the group opened, when it has several.
    tabs: Vec<PageTab>,
    tab: &'static str,
    /// The channel was deleted: its figures stay.
    is_gone: bool,
    /// Those of the deleted channel.
    transcripts: Vec<TranscriptLink>,
    summary: Option<Summary>,
    pub(super) activity: Option<ActivityTab>,
    people: Option<People>,
    posted: Option<Posted>,
    pub(super) deleted: Option<Deleted>,
    settings: Option<SettingsTab>,
}

#[derive(Serialize)]
struct TranscriptLink {
    href: String,
    date: LocalDate,
}

/// What each tab is made from.
pub(super) struct Opened<'a> {
    pub(super) visit: &'a Visit,
    pub(super) files: &'a MemberFiles<'a>,
    pub(super) zone: &'a Tz,
    pub(super) answer: &'a Answer,
    pub(super) id: &'a str,
    /// `/dashboard/{guild_id}/analytics/channels/{channel_id}`
    pub(super) here: &'a str,
    pub(super) period: &'static str,
}

pub(super) fn link(name: &str, href: String, active: bool) -> PageTab {
    PageTab {
        label: text(name),
        icon: "",
        href,
        active,
    }
}

impl Opened<'_> {
    pub(super) fn at(&self, tab: &str, period: &str) -> String {
        if period == USUAL_PERIOD {
            format!("{}/{tab}", self.here)
        } else {
            format!("{}/{tab}?days={period}", self.here)
        }
    }

    /// A date of the bot, or that it isn't known.
    pub(super) fn day(&self, date: Option<&DateTime<Utc>>) -> LocalDate {
        LocalDate::or(date, Written::Day, self.zone, "chd_unknown")
    }

    pub(super) fn moment(&self, date: Option<&DateTime<Utc>>) -> LocalDate {
        LocalDate::or(date, Written::Precise, self.zone, "chd_unknown")
    }

    pub(super) fn guild_id(&self) -> &str {
        self.visit.guild_id()
    }

    pub(super) fn sheet(&self, wanted: Option<&str>, asked: Asked) -> impl Future<Output = Sheet> {
        Box::pin(async move {
            let wanted = wanted.unwrap_or(SUMMARY);
            let (group, tab) = GROUPS
                .iter()
                .find_map(|(name, tabs)| {
                    let (id, _) = tabs.iter().find(|(id, _)| *id == wanted)?;
                    Some((*name, *id))
                })
                .unwrap_or((GROUPS[0].0, SUMMARY));
            let tabs = GROUPS
                .iter()
                .find(|(name, tabs)| *name == group && tabs.len() > 1)
                .map(|(_, tabs)| {
                    tabs.iter()
                        .map(|(id, name)| link(name, self.at(id, self.period), *id == tab))
                        .collect()
                })
                .unwrap_or_default();
            let mut sheet = Sheet {
                rail: self.rail(),
                periods: PERIODS
                    .iter()
                    .map(|(days, name)| link(name, self.at(tab, days), *days == self.period))
                    .collect(),
                groups: GROUPS
                    .iter()
                    .map(|(name, tabs)| link(name, self.at(tabs[0].0, self.period), *name == group))
                    .collect(),
                tabs,
                tab,
                is_gone: self.answer.channel.is_none(),
                transcripts: self.transcripts(),
                summary: None,
                activity: None,
                people: None,
                posted: None,
                deleted: None,
                settings: None,
            };
            match tab {
                ACTIVITY => {
                    sheet.activity = Some(ActivityTab {
                        curve: self.curve(asked, tab),
                        week: Week::of(&self.answer.heatmap, self.zone),
                        days: days::day_rows(&self.answer.activity, self.zone),
                    });
                }
                PEOPLE => sheet.people = Some(self.people(&self.answer.contributors.items).await),
                CONTENT => sheet.posted = Some(Posted::of(self).await),
                MODERATION => sheet.deleted = Some(Deleted::of(self).await),
                SETTINGS => sheet.settings = Some(SettingsTab::of(self).await),
                _ => sheet.summary = Some(self.summary(asked).await),
            }
            sheet
        })
    }

    pub(super) fn curve(&self, asked: Asked, tab: &str) -> Option<ChartCard> {
        let kept = if self.period == USUAL_PERIOD {
            Vec::new()
        } else {
            vec![("days", self.period.to_string())]
        };
        let here = format!("{}/{tab}", self.here);
        days::curve(&self.answer.activity, asked.curve, &here, kept)
    }

    fn transcripts(&self) -> Vec<TranscriptLink> {
        let gone = self.answer.gone.iter();
        gone.flat_map(|gone| &gone.transcripts)
            .map(|transcript| TranscriptLink {
                href: format!("/transcripts/{}", transcript.id),
                date: self.day(transcript.created_at.as_ref()),
            })
            .collect()
    }

    fn rail(&self) -> Rail {
        let answer = self.answer;
        let channel = answer.channel.as_ref();
        let gone = answer.gone.as_ref();
        let category = channel
            .and_then(|channel| channel.category_name.as_deref())
            .or_else(|| gone?.category_name.as_deref());
        let created_at = channel
            .and_then(|channel| channel.created_at.as_ref())
            .or_else(|| gone?.created_at.as_ref());
        let is_private = channel.is_some_and(|channel| channel.is_private);
        let (health, tone) = match answer.health.status.as_str() {
            "HEALTHY" => ("chd_health_healthy", "success"),
            "OVERLOADED" => ("chd_health_overloaded", "warning"),
            "UNDERUSED" => ("chd_health_underused", "warning"),
            "DEAD" => ("chd_health_dead", "danger"),
            _ => ("chd_health_unknown", "neutral"),
        };
        let mut badges = Vec::new();
        // The health of a deleted channel means nothing.
        if channel.is_some() {
            badges.push(Badge {
                label: text(health),
                tone,
                icon: "",
            });
        }
        if is_private {
            badges.push(Badge {
                label: text("chd_private"),
                tone: "warning",
                icon: "lock",
            });
        }
        let share = percent(answer.activity.share.messages_pct, 2);
        let listed = |label: &str, count: usize| {
            CardFact::new(label, count.to_string()).leading_to(self.at(CONTENT, self.period))
        };
        Rail {
            subtitle: category.map_or_else(
                || text("chd_subtitle"),
                |category| text_with("chd_subtitle_with_category", &[("category", category)]),
            ),
            icon: match channel.map(|channel| channel.kind.as_str()) {
                Some("voice" | "stage") => "mic",
                Some("forum") => "messages-square",
                Some("media") => "image",
                Some("announcement") => "megaphone",
                Some("thread") => "git-branch",
                _ => "hash",
            },
            pictures: answer
                .contributors
                .items
                .iter()
                .take(PICTURES)
                .map(|person| {
                    let name = person.user_tag.as_deref().unwrap_or(&person.user_id);
                    let avatar_url = person.avatar_url.as_deref();
                    Picture::of(self.files, &person.user_id, name, avatar_url)
                })
                .collect(),
            badges,
            facts: vec![
                CardFact::new("chd_meta_category", category.unwrap_or("–").to_string()),
                CardFact::dated("chd_meta_created", self.day(created_at)),
                CardFact::new("chd_meta_slowmode", self.slowmode()),
                CardFact::new(
                    "chd_meta_visibility",
                    text(if is_private {
                        "chd_private"
                    } else {
                        "chd_public"
                    }),
                ),
                CardFact::new(
                    "chd_kpi_share",
                    match self.rank() {
                        Some(rank) => format!("{share} · {rank}"),
                        None => share,
                    },
                ),
                listed("chd_meta_threads", answer.content.threads.len()),
                listed("chd_meta_pinned", answer.content.pinned.len()),
            ],
        }
    }

    /// Nothing to show, or the messages aren't recorded.
    pub(super) fn nothing(&self, is_recorded: bool) -> String {
        text(if is_recorded {
            "chd_no_data"
        } else {
            "chd_logging_required"
        })
    }
}
