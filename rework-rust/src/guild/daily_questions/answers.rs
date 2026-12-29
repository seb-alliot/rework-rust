//! What this page answers, as sent in JSON.
use runique::prelude::Serialize;

use base_writing::format::iso_date;
use entities_community_life::{
    daily_question::{self, DailyQuestionStatus},
    daily_question_series,
};

#[derive(Serialize)]
pub struct SeriesAnswer<'a> {
    pub series: Vec<ListedSeries<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedSeries<'a> {
    pub id: String,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub channel_id: &'a str,
    pub enabled: bool,
    pub interval_hours: i32,
    pub reveal_after_hours: i32,
    pub reward_coins: i32,
    pub reward_xp: i32,
    pub reward_clan_points: i32,
    pub allow_member_submissions: bool,
    pub next_run_at: String,
    pub created_at: String,
    /// Those to come first, then the last ones revealed.
    pub questions: Vec<ListedQuestion<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedQuestion<'a> {
    pub id: String,
    pub series_id: String,
    pub author_id: &'a str,
    pub prompt: &'a str,
    pub choices: &'a [String],
    pub answers: &'a [String],
    pub status: &'a DailyQuestionStatus,
    pub message_id: Option<&'a str>,
    pub channel_id: Option<&'a str>,
    pub published_at: Option<String>,
    pub reveal_at: Option<String>,
    pub created_at: String,
    pub author_name: Option<&'a str>,
    pub response_count: i64,
}

#[derive(Serialize)]
pub struct SavedRow {
    pub id: String,
}

impl<'a> ListedSeries<'a> {
    pub fn of(
        series: &'a daily_question_series::Model,
        questions: Vec<ListedQuestion<'a>>,
    ) -> Self {
        Self {
            id: series.id.to_string(),
            guild_id: &series.guild_id,
            name: &series.name,
            channel_id: &series.channel_id,
            enabled: series.enabled,
            interval_hours: series.interval_hours,
            reveal_after_hours: series.reveal_after_hours,
            reward_coins: series.reward_coins,
            reward_xp: series.reward_xp,
            reward_clan_points: series.reward_clan_points,
            allow_member_submissions: series.allow_member_submissions,
            next_run_at: iso_date(&series.next_run_at),
            created_at: iso_date(&series.created_at),
            questions,
        }
    }
}

impl<'a> ListedQuestion<'a> {
    pub fn of(
        question: &'a daily_question::Model,
        author_name: Option<&'a str>,
        response_count: i64,
    ) -> Self {
        Self {
            id: question.id.to_string(),
            series_id: question.series_id.to_string(),
            author_id: &question.author_id,
            prompt: &question.prompt,
            choices: question.choices.as_deref().unwrap_or_default(),
            answers: question.answers.as_deref().unwrap_or_default(),
            status: &question.status,
            message_id: question.message_id.as_deref(),
            channel_id: question.channel_id.as_deref(),
            published_at: question.published_at.as_ref().map(iso_date),
            reveal_at: question.reveal_at.as_ref().map(iso_date),
            created_at: iso_date(&question.created_at),
            author_name,
            response_count,
        }
    }
}
