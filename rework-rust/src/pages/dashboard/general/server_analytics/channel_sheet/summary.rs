//! The summary of the channel and the people who write in it.
use super::{
    PEOPLE, SUMMARY,
    opened_channel::Opened,
    tabs::{People, Row, Summary},
};
use crate::{
    channel_sheet::answer::{Answer, Contributor},
    drawing::{
        chart_card::{written_minutes, written_number},
        sheet_parts::{Asked, Fact, Person},
    },
};
use pages_core::dashboard::shared::{
    forms::form_choices,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{percent, text, text_with},
    },
};

const TOP_CONTRIBUTORS: usize = 5;

impl Opened<'_> {
    /// `3e sur 42 salons`.
    pub(super) fn rank(&self) -> Option<String> {
        let share = &self.answer.activity.share;
        let rank = share.rank.filter(|rank| *rank > 0)?;
        Some(text_with(
            "chd_kpi_rank",
            &[
                ("rank", &rank.to_string()),
                ("total", &share.channel_count.to_string()),
            ],
        ))
    }

    pub(super) fn slowmode(&self) -> String {
        self.answer
            .channel
            .as_ref()
            .and_then(|channel| channel.rate_limit_per_user)
            .filter(|seconds| *seconds > 0)
            .map_or_else(
                || text("chd_none"),
                |seconds| text_with("chd_seconds", &[("value", &seconds.to_string())]),
            )
    }

    pub(super) async fn summary(&self, asked: Asked) -> Summary {
        let Answer {
            activity,
            health,
            contributors,
            ..
        } = self.answer;
        let totals = &activity.totals;
        let top = &contributors.items[..contributors.items.len().min(TOP_CONTRIBUTORS)];
        let pace = &health.metrics;
        Summary {
            description: text_with("chd_trend_subtitle", &[("days", self.period)]),
            peak: totals.peak_date_key.as_deref().map(|key| {
                text_with(
                    "chd_peak",
                    &[
                        (
                            "date",
                            &LocalDate::of_day(key, Written::Day, self.zone).written(),
                        ),
                        ("count", &written_number(totals.peak_messages)),
                    ],
                )
            }),
            curve: self.curve(asked, SUMMARY),
            share: percent(activity.share.messages_pct, 2),
            rank: self.rank().unwrap_or_else(|| "–".to_string()),
            active_days: totals.active_days,
            period: self.period.to_string(),
            a_day: text_with(
                "chd_kpi_avg_per_day",
                &[("value", &written_number(totals.avg_messages_per_day))],
            ),
            authors: written_number(totals.unique_authors_avg),
            voice: written_minutes(totals.voice_minutes),
            voice_share: percent(activity.share.voice_pct, 2),
            people: self.people(top).await,
            people_href: self.at(PEOPLE, self.period),
            health_description: text(if health.configured {
                "chd_health_configured"
            } else {
                "chd_health_not_configured"
            }),
            health: vec![
                Fact::new("chd_health_msg_day", written_number(pace.avg_msg_per_day)),
                Fact::new("chd_health_msg_hour", written_number(pace.avg_msg_per_hour)),
                Fact::new(
                    "chd_health_authors",
                    written_number(pace.unique_authors_avg),
                ),
            ],
            is_excluded: health.excluded,
        }
    }

    pub(super) async fn people(&self, shown: &[Contributor]) -> People {
        let contributors = &self.answer.contributors;
        let ids: Vec<&str> = shown.iter().map(|person| person.user_id.as_str()).collect();
        let known = form_choices::members(self.visit, &ids).await;
        People {
            may_open: self.files.are_open(),
            total: text_with(
                "chd_logged_messages",
                &[("count", &written_number(contributors.total))],
            ),
            rows: shown
                .iter()
                .enumerate()
                .map(|(at, person)| Row {
                    rank: at + 1,
                    person: Person::of(
                        self.guild_id(),
                        self.files,
                        &known,
                        &person.user_id,
                        person.user_tag.as_deref(),
                        person.avatar_url.as_deref(),
                    ),
                    value: format!(
                        "{} · {}",
                        written_number(person.messages),
                        percent(person.share_pct, 2)
                    ),
                    percent: person.share_pct.min(100.0),
                })
                .collect(),
            empty: self.nothing(contributors.available),
        }
    }
}
