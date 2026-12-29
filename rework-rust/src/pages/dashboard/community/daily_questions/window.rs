//! The windows a series and a question are written in, which htmx asks for.
use runique::{http::request::Request as Page, prelude::*};

use super::{PATH, bot_answers::Series, series_named};
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{Visit, render_page},
    server_choices,
    server_clock::clock_of,
};
use tools::{
    forms::form_choices::{Choice, with_missing_choices},
    page::page_links::link_to,
    writing::{
        clock::Clock,
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const SERIES: &str = "pages/dashboard/community/_daily_questions_series.html";
const QUESTION: &str = "pages/dashboard/community/_daily_questions_question.html";

const TEXTS: &[&str] = &[
    "common_close",
    "fun_channel_gone",
    "qotd_add_question",
    "qotd_field_answers",
    "qotd_field_channel",
    "qotd_field_choices",
    "qotd_field_enabled",
    "qotd_field_name",
    "qotd_field_next",
    "qotd_field_question",
    "qotd_field_submissions",
    "qotd_save",
];

/// What the address of a window asks for.
pub(super) enum Asked {
    NewSeries,
    Edit(String),
    /// A question for this series.
    Question(String),
}

#[derive(Serialize)]
struct SeriesWindow {
    title: String,
    /// Where it is saved.
    address: String,
    name: String,
    channels: Vec<Choice>,
    channel_id: String,
    zone: &'static str,
    /// On the clock of the server, until the browser writes it on its own.
    next_run: String,
    next_instant: String,
    numbers: [NumberField; 5],
    takes_suggestions: bool,
    is_enabled: bool,
    text: &'static Texts,
}

#[derive(Serialize)]
struct NumberField {
    name: &'static str,
    label: String,
    value: i64,
    min: i64,
    max: i64,
}

#[derive(Serialize)]
struct QuestionWindow {
    address: String,
    text: &'static Texts,
}

impl Asked {
    /// The window `request` asks for, if any.
    pub(super) fn of(request: &Page) -> Option<Self> {
        let asked = |name| request.get_query(name).map(str::to_string);
        if let Some(id) = asked("edit") {
            Some(Self::Edit(id))
        } else if let Some(id) = asked("ask") {
            Some(Self::Question(id))
        } else {
            asked("new").map(|_| Self::NewSeries)
        }
    }

    pub(super) async fn show(
        self,
        engine: &AEngine,
        visit: &Visit,
        request: Page,
    ) -> Result<Response, Failure> {
        let here = format!("{}/series", link_to(visit.guild_id(), PATH));
        let edited = match self {
            Self::NewSeries => None,
            Self::Edit(id) => Some(series_named(visit, &id).await?),
            Self::Question(id) => {
                let series = series_named(visit, &id).await?;
                let window = QuestionWindow {
                    address: format!("{here}/{}/ask", series.id),
                    text: kept_texts(TEXTS),
                };
                return Ok(render_page(request, QUESTION, None, "window", &window));
            }
        };
        let (clock, channels) = tokio::join!(
            clock_of(engine, visit),
            server_choices::text_channels(visit)
        );
        let window = SeriesWindow::of(edited, &here, &clock?, channels.unwrap_or_default());
        Ok(render_page(request, SERIES, None, "window", &window))
    }
}

impl SeriesWindow {
    fn of(edited: Option<Series>, here: &str, clock: &Clock, channels: Vec<Choice>) -> Self {
        let (title, address) = match &edited {
            Some(series) => ("qotd_edit_series", format!("{here}/{}/save", series.id)),
            None => ("qotd_new_series", format!("{here}/new")),
        };
        let series = edited.unwrap_or_else(|| Series::blank(clock));
        let number = |name, label, value, min, max| NumberField {
            name,
            label: text(label),
            value,
            min,
            max,
        };
        let picked = Some(series.channel_id.clone()).filter(|id| !id.is_empty());
        Self {
            title: text(title),
            address,
            channels: with_missing_choices(channels, &[&picked], &text("fun_channel_gone")),
            zone: clock.zone.name(),
            next_run: clock.field(&series.next_run_at),
            next_instant: series.next_run_at.to_rfc3339(),
            numbers: [
                number(
                    "intervalHours",
                    "qotd_field_interval",
                    series.interval_hours,
                    1,
                    720,
                ),
                number(
                    "revealAfterHours",
                    "qotd_field_reveal",
                    series.reveal_after_hours,
                    1,
                    720,
                ),
                number(
                    "rewardCoins",
                    "qotd_field_coins",
                    series.reward_coins,
                    0,
                    100_000,
                ),
                number("rewardXp", "qotd_field_xp", series.reward_xp, 0, 100_000),
                number(
                    "rewardClanPoints",
                    "qotd_field_clan_points",
                    series.reward_clan_points,
                    0,
                    100_000,
                ),
            ],
            takes_suggestions: series.allow_member_submissions,
            is_enabled: series.enabled,
            name: series.name,
            channel_id: series.channel_id,
            text: kept_texts(TEXTS),
        }
    }
}

impl Series {
    /// What a new one starts from: a question a day, revealed an hour before the next.
    fn blank(clock: &Clock) -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            channel_id: String::new(),
            enabled: true,
            interval_hours: 24,
            reveal_after_hours: 23,
            reward_coins: 0,
            reward_xp: 0,
            reward_clan_points: 0,
            allow_member_submissions: false,
            next_run_at: clock.now,
            questions: Vec::new(),
        }
    }
}
