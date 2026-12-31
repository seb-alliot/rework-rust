//! A confession sent: what may refuse it, its number, its message and its line in the
//! log.
use runique::prelude::*;

use super::{
    Place,
    channels::{private_log, writable},
    message_url, number_lock,
    rules::{NotSent, accepted, filter_words},
    shown::{self, Entry, State, journal},
    targets::{Target, channel_of},
};
use crate::settings::Settings;
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::{
    data_server::data_server,
    db::{now, short_id},
};
use base_discord::requests::messages;
use base_writing::bot_texts::said_with;
use entities_community_life::confession::{ActiveModel, Column, ConfessionStatus, Entity, Model};

/// What the member wrote in the form.
pub struct Draft<'a> {
    pub text: &'a str,
    pub takes_replies: bool,
    pub is_sensitive: bool,
    /// Whether to tell its author of the replies.
    pub tells_replies: bool,
    /// Whether the form said that the staff would see the name. Otherwise it stays
    /// hidden, even if the server shows it since.
    pub knows_staff_reads: bool,
}

pub struct Sent {
    pub number: i32,
    /// Whether the staff has to accept it first.
    pub is_pending: bool,
}

/// Publishes the confession, or leaves it to the staff. `is_filtered` says whether the
/// module of the filters is on.
pub async fn send(
    place: Place<'_>,
    author_id: &str,
    draft: &Draft<'_>,
    is_filtered: bool,
) -> Result<Result<Sent, NotSent>, DbErr> {
    let (db, guild_id) = (&place.engine.db, place.guild_id);
    let settings = Settings::read_or_usual(db, guild_id).await?;
    let channel = writable(guild_id, settings.channel_id.as_deref()).await;
    let Some(channel) = channel else {
        return Ok(Err(NotSent::NotConfigured));
    };
    let is_pending = settings.review_enabled;
    if is_pending && private_log(guild_id, &settings).await.is_none() {
        return Ok(Err(NotSent::NoReview));
    }
    if is_filtered && filter_words::punished(place, author_id, draft.text).await? {
        return Ok(Err(NotSent::Blocked));
    }
    let confession = match keep(place, author_id, draft, &settings, &channel.id).await? {
        Ok(confession) => confession,
        Err(why) => return Ok(Err(why)),
    };

    let (state, url) = if is_pending {
        (State::Pending, None)
    } else {
        (
            State::Published,
            publish(place, &confession, &settings).await,
        )
    };
    let is_published = url.is_some();
    let is_logged = (is_pending || is_published)
        && journal(
            place,
            &settings,
            entry(place, &settings, &confession, state, url),
        )
        .await;
    // Nothing left: it may neither count in the wait, nor wait for a decision nobody can
    // take.
    let is_sent = if is_pending { is_logged } else { is_published };
    if !is_sent {
        // The member still gets their text back when the row stays.
        let forgotten = Entity::delete_by_id(confession.id.as_str()).exec(db).await;
        if let Err(error) = forgotten {
            tracing::error!(%error, guild_id, "confession non envoyée restée en base");
        }
        return Ok(Err(NotSent::Failed));
    }
    Ok(Ok(Sent {
        number: confession.number,
        is_pending,
    }))
}

/// Gives the confession its number and writes it, unless the member has to wait.
async fn keep(
    place: Place<'_>,
    author_id: &str,
    draft: &Draft<'_>,
    settings: &Settings,
    channel_id: &str,
) -> Result<Result<Model, NotSent>, DbErr> {
    let (db, guild_id) = (&place.engine.db, place.guild_id);
    let data_id = data_server(db, guild_id).await;
    let transaction = number_lock::begin(db, guild_id, &data_id).await?;
    let last: Option<NaiveDateTime> = search!(
        Entity =>
        GuildId eq data_id.as_str(),
        AuthorId eq author_id,
        desc CreatedAt
    )
    .into_select()
    .select_only()
    .column(Column::CreatedAt)
    .into_tuple()
    .one(&transaction)
    .await?;
    let text = match accepted(draft.text, last, settings.cooldown_seconds, now()) {
        Ok(text) => text,
        Err(why) => return Ok(Err(why)),
    };
    let highest: Option<i32> = search!(Entity => GuildId eq data_id.as_str(), desc Number)
        .into_select()
        .select_only()
        .column(Column::Number)
        .into_tuple()
        .one(&transaction)
        .await?;
    let status = if settings.review_enabled {
        ConfessionStatus::Pending
    } else {
        ConfessionStatus::Published
    };
    let confession = ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id),
        number: Set(highest.unwrap_or_default() + 1),
        author_id: Set(author_id.to_string()),
        content: Set(text.to_string()),
        channel_id: Set(Some(channel_id.to_string())),
        status: Set(status),
        replies_open: Set(draft.takes_replies),
        sensitive: Set(draft.is_sensitive),
        author_notified: Set(draft.knows_staff_reads),
        notify_replies: Set(draft.takes_replies && draft.tells_replies),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    Ok(Ok(confession))
}

/// Posts the confession and tells the automations of it; gives the address of its message,
/// `None` when it couldn't be posted.
pub(super) async fn publish(
    place: Place<'_>,
    confession: &Model,
    settings: &Settings,
) -> Option<String> {
    let guild_id = place.guild_id;
    let current = settings.channel_id.as_deref();
    let channel = writable(guild_id, channel_of(confession, current)).await?;
    let message = shown::confession(confession, place.lang);
    let message_id = match messages::post(&channel.id, &message).await {
        Ok(message_id) => message_id,
        Err(error) => {
            tracing::warn!(%error, guild_id, "confession non publiée");
            return None;
        }
    };
    // A message the database doesn't know couldn't be removed anymore. Nor may one stay
    // whose confession was removed meanwhile.
    let saved = Entity::update_many()
        .set(ActiveModel {
            message_id: Set(Some(message_id.clone())),
            ..Default::default()
        })
        .filter(Column::Id.eq(confession.id.as_str()))
        .filter(Column::DeletedAt.is_null())
        .exec(&place.engine.db)
        .await;
    if !saved.as_ref().is_ok_and(|saved| saved.rows_affected > 0) {
        if let Err(error) = saved {
            tracing::error!(%error, guild_id, "message d'une confession non enregistré");
        }
        if let Err(error) = messages::remove(&channel.id, &message_id, "").await {
            tracing::error!(%error, guild_id, message_id, "confession restée publiée");
        }
        return None;
    }
    // Never who wrote it: an automation must not be able to tell.
    let event = BusinessEvent::ConfessionPosted {
        channel_id: channel.id.clone(),
        message_id: message_id.clone(),
        number: confession.number.into(),
        content: confession.content.clone(),
    };
    announce(guild_id, &event);
    Some(message_url(guild_id, &channel.id, &message_id))
}

/// The line of a confession in the log.
pub(super) fn entry<'a>(
    place: Place<'_>,
    settings: &Settings,
    confession: &'a Model,
    state: State,
    url: Option<String>,
) -> Entry<'a> {
    let number = confession.number.to_string();
    let is_shown = settings.show_author && confession.author_notified;
    Entry {
        target: Target::confession(confession.id.as_str()),
        state,
        title: said_with(place.lang, "conf_title", &[("number", &number)]),
        content: &confession.content,
        url,
        author_id: is_shown.then_some(confession.author_id.as_str()),
        is_sensitive: confession.sensitive,
        report: None,
    }
}
