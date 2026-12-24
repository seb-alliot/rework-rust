//! The season that runs, and what comes next.
use chrono::TimeDelta;
use runique::prelude::*;

use super::{PODIUM, Reader, page_content::Head, rankings::Recap, standings};
use crate::{
    answer::Season,
    prizes::Prizes,
    standings::{Leaderboards, Standing},
};
use pages_core::dashboard::shared::page::advice::Advice;
use pages_core::dashboard::shared::writing::translated_texts::{
    day, day_and_time, number, text, text_with,
};

/// What is left when the page says that a season ends soon.
const SOON: TimeDelta = TimeDelta::hours(24);

pub(super) const BAR_COLOR: &str = "var(--series-1)";

/// The tab of the season under way.
#[derive(Serialize)]
pub(super) struct Now {
    running: Option<Running>,
    next: Option<Next>,
    recap: Option<Recap>,
}

#[derive(Serialize)]
struct Running {
    advice: Vec<Advice>,
    head: Head,
    end_question: String,
    percent: i64,
    progress: String,
    left: String,
    participants: String,
    total_xp: String,
    days_left: String,
    prizes: Prizes,
    standings: Vec<Standing>,
    ranked: Vec<Standing>,
}

#[derive(Serialize)]
struct Next {
    id: String,
    title: String,
    text: String,
    start_question: String,
}

impl Reader<'_> {
    pub(super) fn now(&self, ranking: Option<Leaderboards>) -> Now {
        let active = self.answer.active_season.as_ref();
        if let Some(season) = active {
            return Now {
                running: Some(self.running(season)),
                next: None,
                recap: None,
            };
        }
        Now {
            running: None,
            next: self.answer.next().map(|season| {
                let date = day(&season.start_date, &self.zone);
                Next {
                    id: season.id.clone(),
                    title: text_with("sea_next_title", &[("name", &season.name)]),
                    text: text_with("sea_next_desc", &[("date", &date)]),
                    start_question: season.start_question(),
                }
            }),
            recap: self.answer.last_ended().map(|season| {
                let date = day(&season.end_date, &self.zone);
                Recap {
                    head: Head::of(
                        season,
                        text_with("sea_recap_title", &[("name", &season.name)]),
                        text_with("sea_recap_desc", &[("date", &date)]),
                    ),
                    board: self.board_address(season),
                    podium: ranking.map(|ranking| {
                        let podium = ranking.leaderboard.iter().take(PODIUM);
                        standings::by_xp(podium, self.guild_id)
                    }),
                    prizes: Prizes::of(season, self.roles),
                }
            }),
        }
    }

    fn running(&self, season: &Season) -> Running {
        let now = Utc::now();
        let answer = self.answer;
        let percent = season.progress(now);
        let left = season.days_left(now).to_string();
        let (participants, total_xp) = answer
            .active_totals
            .as_ref()
            .map_or((answer.active_leaderboard.len() as i64, 0), |totals| {
                (totals.participants, totals.total_xp)
            });
        Running {
            advice: self.advice(season, now),
            head: Head::of(season, season.name.clone(), season.period(&self.zone)),
            end_question: season.end_question(),
            percent,
            progress: text_with("sea_progress", &[("percent", &percent.to_string())]),
            left: text_with("sea_days_left", &[("count", &left)]),
            participants: number(participants),
            total_xp: number(total_xp),
            days_left: left,
            prizes: Prizes::of(season, self.roles),
            standings: standings::by_xp(answer.active_leaderboard.iter(), self.guild_id),
            ranked: standings::by_points(&answer.active_ranked_leaderboard, self.guild_id),
        }
    }

    /// What to know of the season under way, the most pressing first.
    fn advice(&self, season: &Season, now: DateTime<Utc>) -> Vec<Advice> {
        let mut advice = Vec::new();
        // Its first day has come: nothing else says why it doesn't open.
        if let Some(waiting) = self.answer.next().filter(|next| next.start_date <= now) {
            advice.push(Advice {
                level: "info",
                title: text_with("sea_advice_queued_title", &[("name", &waiting.name)]),
                text: text("sea_advice_queued_desc"),
                action: None,
            });
        }
        let blocked: Vec<_> = season
            .role_ids()
            .into_iter()
            .filter_map(|id| {
                let reason = self.roles.refusal(id)?.reason();
                let role = self.roles.name(id);
                let line = text_with("sea_blocked_line", &[("role", role), ("reason", &reason)]);
                Some(format!("• {line}"))
            })
            .collect();
        if !blocked.is_empty() {
            advice.push(Advice {
                level: "warning",
                title: text("sea_advice_blocked_title"),
                text: format!(
                    "{}\n{}",
                    text("sea_advice_blocked_desc"),
                    blocked.join("\n")
                ),
                action: Some(text("sea_btn_edit")),
            });
        }
        if season.count_rewards() == 0 {
            advice.push(Advice {
                level: "info",
                title: text("sea_advice_no_rewards_title"),
                text: text("sea_advice_no_rewards_desc"),
                action: Some(text("sea_advice_no_rewards_action")),
            });
        }
        if season.gives_coins() && !self.economy_is_on {
            advice.push(Advice {
                level: "warning",
                title: text("sea_advice_economy_off_title"),
                text: text("sea_rewards_economy_off"),
                action: None,
            });
        }
        if season.announce_channel_id.is_none() {
            advice.push(Advice {
                level: "info",
                title: text("sea_advice_no_announce_title"),
                text: text("sea_advice_no_announce_desc"),
                action: Some(text("sea_advice_no_announce_action")),
            });
        }
        if season.end_date - now < SOON {
            let date = day_and_time(&season.end_date, &self.zone);
            advice.push(Advice {
                level: "info",
                title: text("sea_advice_ends_soon_title"),
                text: text_with("sea_advice_ends_soon_desc", &[("date", &date)]),
                action: None,
            });
        }
        advice
    }
}
