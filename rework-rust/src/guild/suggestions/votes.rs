//! A vote for a suggestion or against it, and what follows: its message drawn again, and
//! pinned once enough members want it.
use runique::{
    aliases::ADb,
    prelude::*,
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
    translation::Lang,
};

use super::{
    decisions::tell_changed,
    message_search::{PublicMessage, find},
    overview::{self, OwnSettings},
    public_message::{Look, Published, redraw},
    status::Status,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_discord::requests::messages;
use entities_community_life::{
    suggestion::{ActiveModel, Entity, Model},
    suggestion_config as config,
};
use guild_core::network::data_server;

#[derive(Clone, Copy)]
pub enum Side {
    For,
    Against,
}

pub struct Vote<'a> {
    pub guild_id: &'a str,
    pub suggestion_id: &'a str,
    pub user_id: &'a str,
    pub side: Side,
}

/// What became of a vote.
pub enum Voted {
    NotFound,
    /// The staff decided: nobody votes any more.
    Closed,
    /// Counted, and the message shows it.
    Shown,
    /// Counted, but the message couldn't be drawn again.
    NotShown,
    /// Counted, but the message is nowhere to be found.
    WithoutMessage,
}

enum Written {
    NotFound,
    Closed,
    Counted {
        suggestion: Box<Model>,
        has_crossed: bool,
    },
}

/// Counts the vote and shows it, `lang` being the language of the server. `message` is the
/// one voted on, when it is known; it is looked for otherwise.
pub async fn vote(
    engine: &AEngine,
    vote: &Vote<'_>,
    lang: Lang,
    message: Option<PublicMessage>,
) -> Result<Voted, DbErr> {
    let db = &engine.db;
    let guild_id = vote.guild_id;
    let saved = search!(config::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let settings = overview::settings(saved.as_ref(), None);
    let (suggestion, has_crossed) = match write(db, vote, &settings).await? {
        Written::NotFound => return Ok(Voted::NotFound),
        Written::Closed => return Ok(Voted::Closed),
        Written::Counted {
            suggestion,
            has_crossed,
        } => (suggestion, has_crossed),
    };
    tell_changed(guild_id);
    // Told even when the message can't be found.
    if has_crossed {
        announce_threshold(guild_id, &suggestion, settings.vote_threshold);
    }

    let Some(message) = known_or_found(message, &suggestion).await else {
        return Ok(Voted::WithoutMessage);
    };
    let look = Look {
        guild_id,
        lang,
        votes_while_approved: settings.vote_while_approved,
    };
    let id = suggestion.id.as_str();
    let redrawn = redraw(db, &look, &Published::from(&*suggestion), &message).await;
    // Only while it waits: the decision takes the pin away, and one already approved would
    // keep it for ever.
    if has_crossed
        && settings.pin_at_threshold
        && Status::saved(&suggestion.status) == Status::Pending
        && !message.is_pinned
        && let Err(error) = messages::pin(&message.channel_id, &message.message_id, "").await
    {
        tracing::warn!(%error, id, "suggestion non épinglée");
    }
    Ok(match redrawn {
        Ok(()) => Voted::Shown,
        Err(failure) => {
            tracing::warn!(?failure, id, "message de la suggestion non redessiné");
            Voted::NotShown
        }
    })
}

/// Writes the vote: the same side again takes it back, the other one moves it. The row is
/// held meanwhile, for two votes at once, here and on the site, both to count.
async fn write(db: &ADb, vote: &Vote<'_>, settings: &OwnSettings<'_>) -> Result<Written, DbErr> {
    let data_id = data_server(db, vote.guild_id).await;
    let transaction = db.begin().await?;
    let suggestion = search!(Entity => Id eq vote.suggestion_id, GuildId eq data_id)
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(suggestion) = suggestion else {
        return Ok(Written::NotFound);
    };
    if !Status::saved(&suggestion.status).takes_votes(settings.vote_while_approved) {
        return Ok(Written::Closed);
    }

    let mut up = suggestion.upvoters.unwrap_or_default();
    let mut down = suggestion.downvoters.unwrap_or_default();
    let before = up.len();
    let (chosen, other) = match vote.side {
        Side::For => (&mut up, &mut down),
        Side::Against => (&mut down, &mut up),
    };
    if chosen.iter().any(|id| id == vote.user_id) {
        chosen.retain(|id| id != vote.user_id);
    } else {
        chosen.push(vote.user_id.to_string());
        other.retain(|id| id != vote.user_id);
    }
    // Crossed once: votes taken back and given again don't tell it twice.
    let has_crossed = suggestion.threshold_reached_at.is_none()
        && settings.vote_threshold.is_some_and(|threshold| {
            let threshold = i64::from(threshold);
            (before as i64) < threshold && up.len() as i64 >= threshold
        });
    let mut row = ActiveModel {
        id: Unchanged(suggestion.id),
        upvoters: Set(Some(up)),
        downvoters: Set(Some(down)),
        ..Default::default()
    };
    if has_crossed {
        row.threshold_reached_at = Set(Some(now()));
    }
    let suggestion = Box::new(row.update(&transaction).await?);
    transaction.commit().await?;
    Ok(Written::Counted {
        suggestion,
        has_crossed,
    })
}

async fn known_or_found(known: Option<PublicMessage>, suggestion: &Model) -> Option<PublicMessage> {
    if known.is_some() {
        return known;
    }
    let id = suggestion.id.as_str();
    let (channel_id, message_id) = (
        suggestion.channel_id.as_deref(),
        suggestion.message_id.as_deref(),
    );
    let found = find(id, channel_id, message_id).await;
    let found = found.unwrap_or_else(|error| {
        tracing::warn!(%error, id, "message de la suggestion illisible");
        None
    });
    if found.is_none() {
        tracing::warn!(id, "message public de la suggestion introuvable");
    }
    found
}

/// For the automations and the outgoing webhooks.
fn announce_threshold(guild_id: &str, suggestion: &Model, threshold: Option<i32>) {
    let votes = |voters: &Option<Vec<String>>| voters.as_ref().map_or(0, Vec::len) as i64;
    let upvotes = votes(&suggestion.upvoters);
    let event = BusinessEvent::SuggestionThresholdReached {
        suggestion_id: suggestion.id.clone(),
        user_id: suggestion.user_id.clone(),
        username: suggestion.username.clone(),
        title: suggestion.title.clone(),
        category: suggestion.category.clone(),
        content: suggestion.content.clone(),
        upvotes,
        downvotes: votes(&suggestion.downvoters),
        threshold: threshold.map_or(upvotes, i64::from),
        channel_id: suggestion.channel_id.clone(),
        message_id: suggestion.message_id.clone(),
    };
    announce(guild_id, &event);
}
