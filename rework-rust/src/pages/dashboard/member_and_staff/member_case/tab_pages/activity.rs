//! The tab « Activité »: what the member wrote and said since they came, where, and
//! their reputation, as `MemberReputationCard.svelte`.
use runique::prelude::*;

use crate::member_case::{
    Case,
    said::{day, lasting},
};
use guild_reputation::member_summary;
use page_reputation::Adjustment;
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, read_answer},
    page::page_links::{channel_sheet, link_to},
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{number, text, text_with},
    },
};

const REPUTATION: &str = "reputation";
const ADJUSTED: &str = "ADJUSTMENT";

#[derive(Serialize)]
pub struct ActivityTab {
    messages: String,
    voice: String,
    last_seen: LocalDate,
    /// `None` for who doesn't see it, or when the module is off.
    reputation: Option<Reputation>,
    channels: Vec<Channel>,
}

#[derive(Serialize)]
struct Channel {
    name: String,
    sheet: Option<String>,
    count: String,
    percent: f64,
}

/// What `guild::reputation::member_summary` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    total_rep: i64,
    rank: Option<i64>,
    received_votes: i64,
    given_votes: i64,
    received_last7_days: i64,
    recent: Vec<Vote>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Vote {
    kind: String,
    value: i64,
    giver_id: String,
    giver_name: Option<String>,
    reason: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct Reputation {
    points: i64,
    rank: String,
    received: i64,
    this_week: String,
    given: i64,
    recent: Vec<ShownVote>,
    /// Their votes, once they have one.
    history: Option<String>,
    /// For who settles the reputation.
    writes: Option<Writes>,
}

#[derive(Serialize)]
struct ShownVote {
    said: String,
    reason: Option<String>,
    date: LocalDate,
}

#[derive(Serialize)]
struct Writes {
    adjustment: Adjustment,
    /// What the reset asks; `None` when there is nothing to take.
    reset: Option<String>,
}

impl ActivityTab {
    pub async fn ask(case: &Case<'_>) -> Self {
        let profile = case.profile();
        let channels = &case.file.messages_by_channel;
        let most = channels.iter().map(|channel| channel.count).max();
        let most = most.unwrap_or_default().max(1) as f64;
        Self {
            messages: number(profile.map_or(0, |profile| profile.message_count)),
            voice: lasting(profile.map_or(0, |profile| profile.voice_time_seconds)),
            last_seen: day(
                profile.and_then(|profile| profile.last_seen_at.as_ref()),
                case.zone,
            ),
            reputation: Reputation::ask(case).await,
            channels: channels
                .iter()
                .map(|channel| Channel {
                    sheet: channel_sheet(case.visit.guild_id(), &channel.channel_id),
                    name: channel.channel_name.clone(),
                    count: number(channel.count),
                    percent: channel.count as f64 / most * 100.0,
                })
                .collect(),
        }
    }
}

impl Reputation {
    async fn ask(case: &Case<'_>) -> Option<Self> {
        let is_admin = case.visit.member.access.can_manage_settings();
        if case.state.is_off(REPUTATION) || !(is_admin || case.state.may_view(REPUTATION)) {
            return None;
        }
        let visit = case.visit;
        let answer = read_answer::<Answer>(async {
            let member = path_with("user_id", case.id)?;
            member_summary::read(visit.engine(), visit.member.clone(), member).await
        })
        .await?;
        let has_votes =
            answer.received_votes > 0 || answer.given_votes > 0 || !answer.recent.is_empty();
        let has_points = answer.total_rep != 0 || !answer.recent.is_empty();
        let ranked = answer.rank.filter(|_| answer.total_rep > 0);
        Some(Self {
            points: answer.total_rep,
            rank: ranked.map_or_else(|| "-".to_string(), |rank| format!("#{rank}")),
            received: answer.received_votes,
            this_week: text_with(
                "rep_member_card_week",
                &[("count", &answer.received_last7_days.to_string())],
            ),
            given: answer.given_votes,
            recent: answer
                .recent
                .into_iter()
                .map(|vote| vote.shown(case))
                .collect(),
            history: has_votes.then(|| {
                link_to(
                    case.visit.guild_id(),
                    &format!("/{REPUTATION}/history?member={}", case.id),
                )
            }),
            writes: (is_admin || case.state.may_configure(REPUTATION)).then(|| Writes {
                adjustment: Adjustment::default(),
                reset: has_points.then(|| {
                    [
                        text("rep_reset_member_title"),
                        text_with("rep_reset_member_desc", &[("name", case.name)]),
                        format!("• {}", text("rep_reset_impact_tiers")),
                        format!("• {}", text("rep_reset_impact_gains_kept")),
                    ]
                    .join("\n")
                }),
            }),
        })
    }
}

impl Vote {
    fn shown(self, case: &Case<'_>) -> ShownVote {
        let giver = self.giver_name.filter(|name| !name.is_empty());
        let giver = giver.unwrap_or(self.giver_id);
        ShownVote {
            said: if self.kind == ADJUSTED {
                let sign = if self.value > 0 { "+" } else { "" };
                text_with(
                    "rep_member_card_adjusted",
                    &[
                        ("points", &format!("{sign}{}", self.value)),
                        ("name", &giver),
                    ],
                )
            } else {
                text_with("rep_member_card_thanked_by", &[("name", &giver)])
            },
            reason: self.reason.filter(|reason| !reason.is_empty()),
            date: LocalDate::of(&self.created_at, Written::Day, case.zone),
        }
    }
}
