//! An announcement as the members read it, with its poll.
use runique::prelude::Serialize;
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use super::SENT;
use base::{
    common::{database::db::now, writing::format::iso_date},
    discord::server_content::emojis::Emojis,
};
use entities_kotbo_admin::{broadcast_log, broadcast_poll_vote as vote};

/// An announcement, with what the member answered. Its texts still hold the
/// names of the bot's emojis.
pub struct Update {
    pub id: String,
    pub title: String,
    /// Markdown.
    pub message: String,
    pub color: String,
    pub thumbnail_url: Option<String>,
    pub image_url: Option<String>,
    pub footer: Option<String>,
    pub poll: Option<Poll>,
    /// When its poll or its feedback ends.
    pub closes_at: Option<NaiveDateTime>,
    /// The button asking for a feedback.
    pub feedback_label: Option<String>,
    /// The option the member voted for.
    pub my_vote: Option<i32>,
    pub my_feedbacks: i64,
    pub created_at: NaiveDateTime,
    pub finished_at: Option<NaiveDateTime>,
}

pub struct Poll {
    /// Each option with its votes.
    pub options: Vec<(String, i64)>,
    pub closes_at: Option<NaiveDateTime>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPoll<'a> {
    pub options: Vec<PollOption<'a>>,
    pub total: i64,
    pub closes_at: Option<String>,
}

#[derive(Serialize)]
pub struct PollOption<'a> {
    pub label: &'a str,
    pub votes: i64,
}

impl Poll {
    /// `None` for an announcement without a poll. `votes` counts them by
    /// announcement and option.
    pub(super) fn of(
        update: &broadcast_log::Model,
        votes: &HashMap<(String, i32), i64>,
    ) -> Option<Self> {
        let labels = update.poll_options.as_ref().filter(|it| !it.is_empty())?;
        let options = (0..)
            .zip(labels)
            .map(|(index, label)| {
                let votes = votes.get(&(update.id.clone(), index));
                (label.clone(), votes.copied().unwrap_or(0))
            })
            .collect();
        Some(Self {
            options,
            closes_at: update.poll_closes_at,
        })
    }

    pub fn total(&self) -> i64 {
        self.options.iter().map(|(_, votes)| votes).sum()
    }

    pub(super) fn shown(&self) -> ShownPoll<'_> {
        let options: Vec<_> = self
            .options
            .iter()
            .map(|(label, votes)| PollOption {
                label,
                votes: *votes,
            })
            .collect();
        ShownPoll {
            options,
            total: self.total(),
            closes_at: self.closes_at.as_ref().map(iso_date),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAnnouncement<'a> {
    pub id: &'a str,
    pub title: String,
    pub message: String,
    pub color: &'a str,
    pub thumbnail_url: Option<&'a str>,
    pub image_url: Option<&'a str>,
    pub footer_text: Option<String>,
    pub poll_options: Vec<&'a String>,
    pub poll_closes_at: Option<String>,
    pub feedback_label: Option<&'a str>,
    pub poll_results: Option<ShownPoll<'a>>,
    pub my_vote: Option<i32>,
    pub my_feedback_count: i64,
    pub created_at: String,
    pub finished_at: Option<String>,
}

impl Update {
    pub(super) fn shown(&self, emojis: &Emojis) -> ShownAnnouncement<'_> {
        let labels: Vec<&String> = self
            .poll
            .iter()
            .flat_map(|poll| &poll.options)
            .map(|(label, _)| label)
            .collect();
        ShownAnnouncement {
            id: &self.id,
            title: emojis.draw(&self.title),
            message: emojis.draw(&self.message),
            color: &self.color,
            thumbnail_url: self.thumbnail_url.as_deref(),
            image_url: self.image_url.as_deref(),
            footer_text: self.footer.as_deref().map(|footer| emojis.draw(footer)),
            poll_options: labels,
            poll_closes_at: self.closes_at.as_ref().map(iso_date),
            feedback_label: self.feedback_label.as_deref(),
            poll_results: self.poll.as_ref().map(Poll::shown),
            my_vote: self.my_vote,
            my_feedback_count: self.my_feedbacks,
            created_at: iso_date(&self.created_at),
            finished_at: self.finished_at.as_ref().map(iso_date),
        }
    }
}

/// The texts of an announcement in English, French being the usual ones.
#[derive(Default)]
pub(super) struct English {
    pub(super) title: Option<String>,
    pub(super) message: Option<String>,
    pub(super) footer: Option<String>,
}

impl English {
    /// `None` without a message: the bot sends the French texts then.
    pub(super) fn of(translations: Option<&Value>) -> Option<Self> {
        let english = translations?.get("en")?;
        let text = |key: &str| {
            let text = english.get(key)?.as_str()?;
            (!text.is_empty()).then(|| text.to_string())
        };
        Some(Self {
            message: Some(text("message")?),
            title: text("title"),
            footer: text("footerText"),
        })
    }
}

/// The votes of the polls `ids`, by announcement and option.
pub(super) async fn count_votes(
    db: &ADb,
    ids: &[&str],
) -> Result<HashMap<(String, i32), i64>, DbErr> {
    let votes: Vec<(String, i32, i64)> = vote::Entity::find()
        .select_only()
        .columns([vote::Column::BroadcastId, vote::Column::OptionIndex])
        .column_as(vote::Column::UserId.count(), "votes")
        .filter(vote::Column::BroadcastId.is_in(ids.iter().copied()))
        .group_by(vote::Column::BroadcastId)
        .group_by(vote::Column::OptionIndex)
        .into_tuple()
        .all(db)
        .await?;
    Ok(votes
        .into_iter()
        .map(|(id, option, votes)| ((id, option), votes))
        .collect())
}

/// The announcement `id`, unless it didn't go out.
pub(super) async fn sent_announcement(
    db: &ADb,
    id: &str,
) -> Result<Option<broadcast_log::Model>, DbErr> {
    search!(broadcast_log::Entity => Id eq id, Status eq SENT)
        .first(db)
        .await
}

pub(super) fn is_closed(update: &broadcast_log::Model) -> bool {
    update.poll_closes_at.is_some_and(|at| at <= now())
}
