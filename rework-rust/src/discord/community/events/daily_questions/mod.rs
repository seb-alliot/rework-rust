//! The questions of the day: every minute, the open ones whose time is up are revealed,
//! then the series that are due post their next one.
pub mod answers;
mod reveal;

use runique::{chrono::TimeDelta, prelude::*, translation::Lang};

use super::{EVENTS, QUESTION};
use base_database::db::now;
use base_discord::{
    requests::messages::{
        self, Message,
        components::{Button, Component, Style},
    },
    server_content::channels,
};
use base_writing::discord_text::without_format;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    server::servers::{is_still_served, runs},
};
use entities_community_life::{
    daily_question::{self as question, DailyQuestionStatus},
    daily_question_series::{ActiveModel, Column, Entity, Model},
};
use guild_core::language::spoken_on;

pub async fn run(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let now = now();
    let opened = DailyQuestionStatus::Open;
    let due = search!(question::Entity => Status eq opened, RevealAt lte now)
        .into_select()
        .find_also_related(Entity)
        .all(db)
        .await?;
    for (question, series) in due {
        let Some(series) = series else { continue };
        if !is_played(engine, &series.guild_id).await? {
            continue;
        }
        if let Err(failure) = reveal::reveal(engine, &question, &series).await {
            tracing::error!(%failure, question_id = %question.id, "question du jour non révélée");
        }
    }

    let due = search!(Entity => Enabled eq true, NextRunAt lte now)
        .all(db)
        .await?;
    for series in &due {
        if !is_played(engine, &series.guild_id).await? {
            continue;
        }
        if let Err(failure) = publish(db, series, now).await {
            tracing::error!(%failure, series_id = %series.id, "question du jour non publiée");
        }
    }
    Ok(())
}

async fn is_played(engine: &AEngine, guild_id: &str) -> Result<bool, DbErr> {
    Ok(is_still_served(guild_id).await && runs(engine, guild_id, EVENTS).await?)
}

/// The next time of the series on its own grid: what was missed isn't made up for.
fn next_run(series: &Model, now: NaiveDateTime) -> NaiveDateTime {
    let step = i64::from(series.interval_hours.max(1));
    let missed = (now - series.next_run_at).num_hours().max(0) / step;
    series.next_run_at + TimeDelta::hours((missed + 1) * step)
}

/// Posts the oldest question that waits.
async fn publish(db: &ADb, series: &Model, now: NaiveDateTime) -> Result<(), Failed> {
    // The time first: what fails isn't tried again every minute.
    let taken = Entity::update_many()
        .set(ActiveModel {
            next_run_at: Set(next_run(series, now)),
            ..Default::default()
        })
        .filter(Column::Id.eq(series.id.as_str()))
        .filter(Column::NextRunAt.eq(series.next_run_at))
        .exec(db)
        .await?;
    if taken.rows_affected == 0 {
        return Ok(());
    }
    let queued = DailyQuestionStatus::Queued;
    let waiting = search!(question::Entity =>
        SeriesId eq series.id.as_str(), Status eq queued, asc CreatedAt)
    .first(db)
    .await?;
    let Some(waiting) = waiting else {
        return Ok(());
    };
    let Some(channel_id) = channel(&series.guild_id, &series.channel_id).await? else {
        tracing::warn!(series_id = %series.id, "salon des questions du jour inaccessible");
        return Ok(());
    };

    let lang = spoken_on(db, &series.guild_id).await;
    let reveal_at = now + TimeDelta::hours(series.reveal_after_hours.into());
    let when = format!("<t:{}:R>", reveal_at.and_utc().timestamp());
    let choices = waiting.choices.as_deref().unwrap_or_default();
    let choices = choices.iter().zip(1..);
    let choices = choices.map(|(choice, number): (_, usize)| format!("{number}. {choice}"));
    let parts = [
        format!("❓ **{}**", without_format(&series.name)),
        waiting.prompt.clone(),
        choices.collect::<Vec<_>>().join("\n"),
        format!("-# {}", said_with(lang, "qotd_footer", &[("when", &when)])),
    ];
    let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    let message =
        Message::text(parts.join("\n\n")).with_components(buttons(series, Some(&waiting.id), lang));
    let message_id = messages::post(&channel_id, &message).await?;
    question::Entity::update_many()
        .set(question::ActiveModel {
            status: Set(DailyQuestionStatus::Open),
            message_id: Set(Some(message_id)),
            channel_id: Set(Some(channel_id)),
            published_at: Set(Some(now)),
            reveal_at: Set(Some(reveal_at)),
            ..Default::default()
        })
        .filter(question::Column::Id.eq(waiting.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}

/// The channel, when the bot may write in it.
async fn channel(guild_id: &str, channel_id: &str) -> Result<Option<String>, Failed> {
    let found = channels::to_write_in(guild_id, channel_id).await?;
    Ok(found.map(|channel| channel.id))
}

/// To answer an open question, and to suggest one when the series takes them.
fn buttons(series: &Model, question_id: Option<&str>, lang: Lang) -> Vec<Component> {
    let mut buttons = Vec::new();
    if let Some(id) = question_id {
        let label = said(lang, "qotd_answer_button");
        let name = format!("{QUESTION}answer:{id}");
        buttons.push(Button::new(Style::Primary, name, label));
    }
    if series.allow_member_submissions {
        let label = said(lang, "qotd_propose_button");
        let name = format!("{QUESTION}propose:{}", series.id);
        buttons.push(Button::new(Style::Secondary, name, label));
    }
    if buttons.is_empty() {
        return Vec::new();
    }
    vec![Component::buttons(buttons)]
}

/// What a member wrote, shown again by the bot: neither formatted nor leading anywhere.
fn quoted(text: &str) -> String {
    let words = text.split_whitespace().map(|word| {
        let lower = word.to_lowercase();
        let starts = ["http://", "https://", "discord.gg/"];
        let address = starts.iter().filter_map(|start| lower.find(start)).min();
        match address.and_then(|at| word.get(..at)) {
            Some(before) => format!("{before}…"),
            None if address.is_some() => "…".to_string(),
            None => word.to_string(),
        }
    });
    without_format(&words.collect::<Vec<_>>().join(" "))
}
