//! Posting the copy of a message on the starboard, or writing over the one already there.
//!
//! Reactions are counted by the bot, and by the dashboard when a message is let back: who
//! posts first reserves the message on its row, so it is never posted twice.
// Bot: starboardService.ts, `postHighlight` and `editHighlight`.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition, translation::Lang};

use crate::{
    board::{board_copy, featuring, recount::NotCounted},
    configuration::kept_settings::KeptSettings,
    showing::overview::NEEDED_TO_VOTE,
    voting::{emojis, votes::Votes},
    written,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::messages::{self, Posted},
    rights::bot_rights,
    server_content::server,
};
use base_scheduling::background::run_in_background;
use entities_progression::starboard_entry::{ActiveModel, Column, Entity, Model};

/// Longer than Discord may make a message wait: past it, who reserved it stopped halfway.
const RESERVED_MINUTES: i64 = 10;
/// The one right the starboard does without.
const REACTING: &str = "AddReactions";

/// A message with enough votes, as it is now.
pub(crate) struct Counted<'a> {
    pub engine: &'a AEngine,
    pub guild_id: &'a str,
    pub board_id: &'a str,
    pub settings: &'a KeptSettings,
    pub entry: &'a Model,
    pub message: &'a Posted,
    pub votes: Votes,
    pub lang: Lang,
}

impl Counted<'_> {
    async fn drawn(&self) -> messages::Message {
        let (guild_id, settings) = (self.guild_id, self.settings);
        board_copy::drawn(guild_id, self.message, settings, self.votes, self.lang).await
    }
}

pub(crate) async fn edit(counted: &Counted<'_>, copy: &Posted) {
    let drawn = counted.drawn().await;
    if let Err(error) = messages::edit(&copy.channel_id, &copy.id, &drawn).await {
        let copy_id = copy.id.as_str();
        tracing::error!(%error, copy_id, "message à la une non mis à jour");
    }
}

/// Posts the copy, instead of the one of `entry` when it has one that is gone.
pub(crate) async fn publish(counted: &Counted<'_>) -> Result<(), NotCounted> {
    let Counted {
        engine,
        guild_id,
        board_id,
        settings,
        entry,
        ..
    } = *counted;
    let db = &engine.db;
    let Some(lacking) = lacking_on(guild_id, board_id).await? else {
        return Ok(());
    };
    if lacking.iter().any(|right| *right != REACTING) {
        tracing::warn!(guild_id, board_id, ?lacking, "salon à la une fermé au bot");
        return Ok(());
    }
    if !is_reserved(db, entry).await? {
        return Ok(());
    }
    let copy_id = match messages::post(board_id, &counted.drawn().await).await {
        Ok(copy_id) => copy_id,
        Err(error) => {
            let message_id = entry.message_id.as_str();
            tracing::error!(%error, message_id, "message non publié à la une");
            release(db, &entry.id).await?;
            return Ok(());
        }
    };
    let kept = keep(db, &entry.id, board_id, &copy_id).await;
    if !matches!(kept, Ok(true)) {
        // Deleted or taken off by the staff meanwhile, or the row can't be written: this
        // copy would stay there for good.
        if let Err(error) = messages::remove(board_id, &copy_id, "").await {
            tracing::warn!(%error, copy_id, "message à la une non supprimé");
        }
        kept?;
        return Ok(());
    }
    tell_pages(guild_id, live_updates::STARBOARD);

    let posted = Model {
        star_message_id: Some(copy_id.clone()),
        star_channel_id: Some(board_id.to_string()),
        ..entry.clone()
    };
    let (own_engine, own_settings) = (engine.clone(), settings.clone());
    let (server_id, lang) = (guild_id.to_string(), counted.lang);
    run_in_background("suites d'un message à la une", async move {
        featuring::follow(&own_engine, &server_id, &own_settings, &posted, lang).await
    });
    if settings.auto_react_embed && lacking.is_empty() {
        emojis::start_votes(guild_id, settings, board_id, &copy_id).await;
    }
    Ok(())
}

/// What the bot lacks in the channel; `None` when the server doesn't have it.
async fn lacking_on(
    guild_id: &str,
    board_id: &str,
) -> Result<Option<Vec<&'static str>>, DiscordError> {
    let known = server::server(guild_id).await?;
    let Some(known) = (*known).as_ref() else {
        return Ok(None);
    };
    if known.channel(board_id).is_none() {
        return Ok(None);
    }
    let bot = bot_rights::on_server(guild_id).await;
    Ok(bot.map(|bot| bot.lacks_in(known, board_id, &NEEDED_TO_VOTE)))
}

/// Reserves the message, until [`keep`] or [`release`]; `false` when somebody else is
/// posting it, or did, or when the staff took it off.
async fn is_reserved(db: &ADb, entry: &Model) -> Result<bool, DbErr> {
    let is_free = match written(&entry.star_message_id) {
        Some(gone) => Condition::all().add(Column::StarMessageId.eq(gone)),
        None => {
            let abandoned = now() - TimeDelta::minutes(RESERVED_MINUTES);
            let is_unreserved = Condition::any()
                .add(Column::PostedAt.is_null())
                .add(Column::PostedAt.lt(abandoned));
            Condition::all()
                .add(Column::StarMessageId.is_null())
                .add(is_unreserved)
        }
    };
    let reserved = Entity::update_many()
        .set(ActiveModel {
            star_message_id: Set(None),
            star_channel_id: Set(None),
            posted_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(entry.id.as_str()))
        .filter(Column::BlockedAt.is_null())
        .filter(is_free)
        .exec(db)
        .await?;
    Ok(reserved.rows_affected > 0)
}

async fn release(db: &ADb, entry_id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            posted_at: Set(None),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(entry_id))
        .filter(Column::StarMessageId.is_null())
        .exec(db)
        .await?;
    Ok(())
}

/// Writes the copy on the row; `false` when the message may not be shown any more.
async fn keep(db: &ADb, entry_id: &str, board_id: &str, copy_id: &str) -> Result<bool, DbErr> {
    let kept = Entity::update_many()
        .set(ActiveModel {
            star_message_id: Set(Some(copy_id.to_string())),
            star_channel_id: Set(Some(board_id.to_string())),
            posted_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(entry_id))
        .filter(Column::StarMessageId.is_null())
        .filter(Column::BlockedAt.is_null())
        .exec(db)
        .await?;
    Ok(kept.rows_affected > 0)
}
