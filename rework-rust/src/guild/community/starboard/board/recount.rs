//! Counting the votes of a message again, and setting its copy right: posted once there are
//! enough, written over after that, taken off when they are no longer enough.
// Bot: starboardService.ts, `refreshEntry`.
use std::fmt;

use runique::{prelude::*, sea_orm::SqlErr};
use sea_query::Func;

use crate::{
    board::{
        board_copy::{excerpt, kept_image},
        publishing::{self, Counted},
        withdrawal::{forget, withdraw},
    },
    configuration::kept_settings::KeptSettings,
    voting::{
        guards::{is_kept_off, parent_of_thread},
        votes::{Votes, votes_under},
    },
    written,
};
use base_database::db::{now, short_id};
use base_discord::{
    DiscordError,
    requests::messages::{self, Posted},
    server_content::{channel_details, server},
};
use base_redis::server_language;
use entities_progression::starboard_entry::{ActiveModel, Column, Entity, Model};
use guild_core::language;

/// Why the votes weren't counted. Nothing was changed for them: the next one counts all.
#[derive(Debug)]
pub enum NotCounted {
    Discord(DiscordError),
    Database(DbErr),
}

impl fmt::Display for NotCounted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Discord(error) => write!(f, "Discord : {error}"),
            Self::Database(error) => write!(f, "base : {error}"),
        }
    }
}

impl From<DiscordError> for NotCounted {
    fn from(error: DiscordError) -> Self {
        Self::Discord(error)
    }
}

impl From<DbErr> for NotCounted {
    fn from(error: DbErr) -> Self {
        Self::Database(error)
    }
}

/// The channel and the message a copy was made of; `None` for any other message.
pub async fn source_of(
    db: &ADb,
    guild_id: &str,
    copy_id: &str,
) -> Result<Option<(String, String)>, DbErr> {
    let entry = search!(Entity => GuildId eq guild_id, StarMessageId eq copy_id)
        .first(db)
        .await?;
    Ok(entry.map(|entry| (entry.channel_id, entry.message_id)))
}

/// Everything is read again from Discord: nothing is lost of what happened meanwhile.
pub async fn recount(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    message_id: &str,
) -> Result<(), NotCounted> {
    let db = &engine.db;
    let Some(settings) = KeptSettings::read(engine, guild_id).await? else {
        return Ok(());
    };
    let Some(board_id) = settings.board_id() else {
        return Ok(());
    };
    let entry = search!(Entity => GuildId eq guild_id, MessageId eq message_id)
        .first(db)
        .await?;
    let (channel, message) = tokio::try_join!(
        channel_details::read(guild_id, channel_id),
        messages::read(channel_id, message_id),
    )?;
    let (Some(channel), Some(message)) = (channel, message) else {
        // One the bot may no longer read isn't gone: `is_there` fails, and it stays shown.
        if let Some(entry) = &entry
            && !messages::is_there(channel_id, message_id).await?
        {
            forget(db, guild_id, entry, Some(board_id)).await?;
        }
        return Ok(());
    };
    if message.author.bot && !settings.allow_bots {
        return Ok(());
    }
    let is_blocked = entry
        .as_ref()
        .is_some_and(|entry| entry.blocked_at.is_some());
    let kept_off = if is_blocked {
        Some("STAFF")
    } else if is_kept_off(guild_id, &settings, &message, &channel, entry.is_some()).await? {
        Some("GUARD")
    } else {
        None
    };
    if let Some(reason) = kept_off {
        if let Some(entry) = &entry {
            withdraw(db, guild_id, entry, Some(board_id), reason).await?;
        }
        return Ok(());
    }

    let copy = match entry.as_ref().and_then(|entry| copy_of(entry, board_id)) {
        Some((star_channel_id, copy_id)) => {
            let copy = messages::read(star_channel_id, copy_id).await?;
            // Hidden from the bot, it would be posted twice in the same channel.
            if copy.is_none()
                && star_channel_id == board_id
                && messages::is_there(star_channel_id, copy_id).await?
            {
                return Ok(());
            }
            copy
        }
        None => None,
    };
    let votes = votes_of(&message, copy.as_ref(), &settings).await?;
    let threshold = settings.threshold_in(channel_id, parent_of_thread(&channel));
    let is_enough = i64::from(votes.score()) >= threshold;
    let entry = match entry {
        Some(entry) => write(db, entry, &message, votes).await?,
        // Never shown: nothing is kept of it.
        None if !is_enough => None,
        None => Some(create(db, guild_id, &message, votes).await?),
    };
    let Some(entry) = entry else {
        return Ok(());
    };
    if !is_enough && settings.remove_below_threshold {
        withdraw(db, guild_id, &entry, Some(board_id), "BELOW_THRESHOLD").await?;
        return Ok(());
    }

    let chosen = server_language::chosen(engine, guild_id).await;
    let counted = Counted {
        engine,
        guild_id,
        board_id,
        settings: &settings,
        entry: &entry,
        message: &message,
        votes,
        lang: language::spoken(guild_id, chosen.as_deref()).await,
    };
    match &copy {
        Some(copy) => publishing::edit(&counted, copy).await,
        // A copy deleted by hand comes back, even with fewer votes than it took.
        None if is_enough || entry.star_message_id.is_some() => {
            publishing::publish(&counted).await?;
        }
        None => {}
    }
    Ok(())
}

/// Where the copy is.
fn copy_of<'a>(entry: &'a Model, board_id: &'a str) -> Option<(&'a str, &'a str)> {
    let copy_id = written(&entry.star_message_id)?;
    Some((written(&entry.star_channel_id).unwrap_or(board_id), copy_id))
}

/// The votes under the message, and under its copy when they count.
async fn votes_of(
    message: &Posted,
    copy: Option<&Posted>,
    settings: &KeptSettings,
) -> Result<Votes, DiscordError> {
    // Nobody votes for oneself. The bot's own reactions are never counted already.
    let author_id = message.author.id.as_str();
    let is_left_out = settings.ignore_author_votes
        && !(message.author.bot && server::bot_id().await? == author_id);
    let left_out = is_left_out.then_some(author_id);
    let votes = votes_under(message, settings, left_out).await?;
    Ok(match copy.filter(|_| settings.count_embed_reactions) {
        Some(copy) => votes.with(votes_under(copy, settings, left_out).await?),
        None => votes,
    })
}

/// The row of a message that has enough votes for the first time.
async fn create(
    db: &ADb,
    guild_id: &str,
    message: &Posted,
    votes: Votes,
) -> Result<Model, NotCounted> {
    let created = ActiveModel {
        id: Set(short_id()),
        guild_id: Set(guild_id.to_string()),
        channel_id: Set(message.channel_id.clone()),
        message_id: Set(message.id.clone()),
        author_id: Set(message.author.id.clone()),
        upvotes: Set(votes.up),
        downvotes: Set(votes.down),
        score: Set(votes.score()),
        peak_score: Set(votes.score()),
        excerpt: Set(excerpt(message)),
        image_url: Set(kept_image(message)),
        ..Default::default()
    }
    .insert(db)
    .await;
    let error = match created {
        Ok(entry) => return Ok(entry),
        Err(error) => error,
    };
    if !matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) {
        return Err(error.into());
    }
    // Somebody else counted the same votes at the same time: their row serves. A copy they
    // posted isn't one this count missed: it is left alone.
    let message_id = message.id.as_str();
    let theirs = search!(Entity => GuildId eq guild_id, MessageId eq message_id)
        .first(db)
        .await?;
    let theirs = theirs.ok_or(NotCounted::Database(error))?;
    Ok(Model {
        star_message_id: None,
        ..theirs
    })
}

/// Writes the votes, and what the gallery shows of the message, which may have been edited.
/// `entry` keeps the copy it was read with: another posted since isn't posted again.
/// `None` when its row went meanwhile.
async fn write(
    db: &ADb,
    entry: Model,
    message: &Posted,
    votes: Votes,
) -> Result<Option<Model>, DbErr> {
    let score = votes.score();
    let highest = Func::greatest([Expr::col(Column::PeakScore), Expr::val(score)]);
    let written = Entity::update_many()
        .set(ActiveModel {
            upvotes: Set(votes.up),
            downvotes: Set(votes.down),
            score: Set(score),
            excerpt: Set(excerpt(message)),
            image_url: Set(kept_image(message)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .col_expr(Column::PeakScore, Expr::expr(highest))
        .filter(Column::Id.eq(entry.id.as_str()))
        .exec(db)
        .await?;
    Ok((written.rows_affected > 0).then_some(Model { score, ..entry }))
}
