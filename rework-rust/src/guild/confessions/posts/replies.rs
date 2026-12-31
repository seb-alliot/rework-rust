//! A reply to a confession, under a mask, in the thread of its message.
use runique::{
    chrono::TimeDelta,
    prelude::*,
    sea_orm::{Condition, DatabaseTransaction},
};

use super::{
    Place, message_url, number_lock,
    private_messages::tell,
    reply_thread::{post_in, thread_of},
    rules::{NotSent, accepted, filter_words, masks},
    shown::{self, Entry, State, journal},
    targets::Target,
};
use crate::settings::Settings;
use base_database::{
    data_server::data_server,
    db::{now, short_id},
};
use base_discord::{DiscordError, requests::messages};
use base_discord_people::identities::server_name;
use base_writing::bot_texts::{said, said_with};
use entities_community_life::{
    confession,
    confession_reply::{ActiveModel, Column, Entity, Model},
};

/// The author of a confession isn't told of its replies more often.
const MINUTES_BETWEEN_NOTICES: i64 = 10;

/// Publishes the reply; gives the mask its author wears. `knows_staff_reads` is as
/// in [`super::Draft`], `is_filtered` as in [`super::send`].
pub async fn reply(
    place: Place<'_>,
    author_id: &str,
    confession_id: &str,
    text: &str,
    knows_staff_reads: bool,
    is_filtered: bool,
) -> Result<Result<String, NotSent>, DbErr> {
    let (db, guild_id, lang) = (&place.engine.db, place.guild_id, place.lang);
    let settings = Settings::read_or_usual(db, guild_id).await?;
    if is_filtered && filter_words::punished(place, author_id, text).await? {
        return Ok(Err(NotSent::Blocked));
    }
    let cooldown = settings.reply_cooldown_seconds;
    let kept = keep(place, author_id, confession_id, text, cooldown).await?;
    let (confession, reply) = match kept {
        Ok(kept) => kept,
        Err(why) => return Ok(Err(why)),
    };

    let mask = match reply.mask {
        Some(mask) => masks::name(mask, lang),
        None => said(lang, "conf_mask_author"),
    };
    let Some((thread_id, message_id)) = publish(place, &confession, &reply, &mask, &settings).await
    else {
        // The member still gets their text back when the row stays.
        let forgotten = Entity::delete_by_id(reply.id.as_str()).exec(db).await;
        if let Err(error) = forgotten {
            tracing::error!(%error, guild_id, "réponse non envoyée restée en base");
        }
        return Ok(Err(NotSent::Failed));
    };

    let number = confession.number.to_string();
    let entry = Entry {
        target: Target::reply(reply.id.as_str()),
        state: State::Published,
        title: said_with(
            lang,
            "conf_log_reply_title",
            &[("number", &number), ("mask", &mask)],
        ),
        content: &reply.content,
        url: Some(message_url(guild_id, &thread_id, &message_id)),
        author_id: (settings.show_author && knows_staff_reads).then_some(author_id),
        is_sensitive: false,
        report: None,
    };
    journal(place, &settings, entry).await;
    if confession.author_id != author_id {
        notify_author(place, &confession).await;
    }
    Ok(Ok(mask))
}

/// Writes the reply with the mask of its author, unless the confession is closed or the
/// member has to wait.
async fn keep(
    place: Place<'_>,
    author_id: &str,
    confession_id: &str,
    text: &str,
    cooldown_seconds: i32,
) -> Result<Result<(confession::Model, Model), NotSent>, DbErr> {
    let (db, guild_id) = (&place.engine.db, place.guild_id);
    let data_id = data_server(db, guild_id).await;
    let transaction = number_lock::begin(db, guild_id, &data_id).await?;
    let confession = search!(
        confession::Entity =>
        Id eq confession_id,
        GuildId eq data_id.as_str()
    )
    .into_select()
    .one(&transaction)
    .await?;
    let open = confession.filter(|confession| {
        confession.message_id.is_some()
            && confession.replies_open
            && confession.deleted_at.is_none()
    });
    let Some(confession) = open else {
        return Ok(Err(NotSent::Closed));
    };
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
    let text = match accepted(text, last, cooldown_seconds, now()) {
        Ok(text) => text,
        Err(why) => return Ok(Err(why)),
    };
    // The author of the confession answers as such.
    let mask = if confession.author_id == author_id {
        None
    } else {
        Some(mask_of(&transaction, confession_id, author_id).await?)
    };
    let reply = ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id),
        confession_id: Set(confession.id.clone()),
        author_id: Set(author_id.to_string()),
        mask: Set(mask),
        content: Set(text.to_string()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    Ok(Ok((confession, reply)))
}

/// The mask the member already wears under this confession, else one nobody has.
async fn mask_of(
    transaction: &DatabaseTransaction,
    confession_id: &str,
    author_id: &str,
) -> Result<i32, DbErr> {
    let worn: Vec<(String, i32)> = search!(
        Entity =>
        ConfessionId eq confession_id,
        Mask not_null
    )
    .into_select()
    .select_only()
    .columns([Column::AuthorId, Column::Mask])
    .distinct()
    .into_tuple()
    .all(transaction)
    .await?;
    let own = worn.iter().find(|(by, _)| by == author_id);
    Ok(match own {
        Some((_, mask)) => *mask,
        None => masks::drawn(&worn.iter().map(|(_, mask)| *mask).collect()),
    })
}

/// Posts the reply; gives its thread and its message, `None` when it couldn't be posted
/// or kept.
async fn publish(
    place: Place<'_>,
    confession: &confession::Model,
    reply: &Model,
    mask: &str,
    settings: &Settings,
) -> Option<(String, String)> {
    let guild_id = place.guild_id;
    let message = shown::reply(reply, mask, place.lang);
    let posted = async {
        let Some(thread_id) = thread_of(place, confession, settings).await? else {
            return Ok(None);
        };
        let message_id = post_in(&thread_id, &message).await?;
        Ok::<_, DiscordError>(Some((thread_id, message_id)))
    };
    let (thread_id, message_id) = match posted.await {
        Ok(posted) => posted?,
        Err(error) => {
            tracing::warn!(%error, guild_id, "réponse à une confession non publiée");
            return None;
        }
    };
    // As for a confession: a message the database doesn't know couldn't be removed.
    let saved = Entity::update_many()
        .set(ActiveModel {
            message_id: Set(Some(message_id.clone())),
            ..Default::default()
        })
        .filter(Column::Id.eq(reply.id.as_str()))
        .exec(&place.engine.db)
        .await;
    if let Err(error) = saved {
        tracing::error!(%error, guild_id, "message d'une réponse non enregistré");
        if let Err(error) = messages::remove(&thread_id, &message_id, "").await {
            tracing::error!(%error, guild_id, message_id, "réponse restée publiée");
        }
        return None;
    }
    Some((thread_id, message_id))
}

/// Tells the author who asked for it, not at every reply, and without its text: that
/// stays on the server.
async fn notify_author(place: Place<'_>, confession: &confession::Model) {
    use confession::{ActiveModel, Column, Entity};

    let Some(message_id) = confession.message_id.as_deref() else {
        return;
    };
    let (guild_id, at) = (place.guild_id, now());
    let earlier = at - TimeDelta::minutes(MINUTES_BETWEEN_NOTICES);
    let due = Condition::any()
        .add(Column::ReplyNotifiedAt.is_null())
        .add(Column::ReplyNotifiedAt.lt(earlier));
    let claimed = Entity::update_many()
        .set(ActiveModel {
            reply_notified_at: Set(Some(at)),
            ..Default::default()
        })
        .filter(Column::Id.eq(confession.id.as_str()))
        .filter(Column::NotifyReplies.eq(true))
        .filter(due)
        .exec(&place.engine.db)
        .await;
    match claimed {
        Ok(claimed) if claimed.rows_affected > 0 => {}
        Ok(_) => return,
        Err(error) => {
            tracing::warn!(%error, guild_id, "auteur d'une confession non prévenu");
            return;
        }
    }
    let number = confession.number.to_string();
    let server = server_name(guild_id).await;
    let url = format!("https://discord.com/channels/{guild_id}/{message_id}");
    let told = said_with(
        place.lang,
        "conf_dm_reply",
        &[("number", &number), ("url", &url), ("server", &server)],
    );
    tell(place, &confession.author_id, told, &server).await;
}
