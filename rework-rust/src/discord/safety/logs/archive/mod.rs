//! The messages a server wants kept (`messageLogging.ts`), those of the bots too: the
//! dashboard searches among them.
pub mod old_lines;
mod row;

use runique::prelude::*;
use sea_query::OnConflict;
use twilight_model::{
    channel::{ChannelType, message::MessageFlags},
    gateway::event::Event,
};

use crate::{kept_settings, known_names, waiting_lines::WaitingLines};
use base_database::db::now;
use discord_shared::{checks::failures::Failed, messages::places, module::Heard};
use entities_measures::message_log::{self, Column, Entity};

static WAITING: LazyLock<WaitingLines<message_log::ActiveModel>> = LazyLock::new(|| {
    let already_there = || {
        OnConflict::column(Column::MessageId)
            .do_nothing()
            .to_owned()
    };
    WaitingLines::new(200, Duration::from_millis(250), already_there, |_| {})
});

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let Event::MessageCreate(message) = &heard.event else {
        return Ok(());
    };
    let Some(guild) = message.guild_id else {
        return Ok(());
    };
    let flags = message.flags;
    // The bot hears its own answers only one member sees.
    let is_private = flags.is_some_and(|flags| flags.contains(MessageFlags::EPHEMERAL));
    let is_empty = message.content.is_empty()
        && message.attachments.is_empty()
        && message.sticker_items.is_empty();
    if is_private || is_empty {
        return Ok(());
    }
    let channel = message.channel_id.get();
    let kind = message.channel_type;
    if !is_wanted(heard, guild.get(), channel, kind).await {
        return Ok(());
    }
    let known = known_names::of_channel(guild.get(), channel).await;
    let kind = kind.or(known.as_ref().map(|known| known.kind));
    if kind.is_some_and(|kind| !is_archived(kind)) {
        return Ok(());
    }
    let name = known.map(|known| known.name);
    let name = name.filter(|name| !name.is_empty());
    let name = name.unwrap_or_else(|| channel.to_string());
    WAITING.add(&heard.engine.db, row::of(message, guild.get(), name));
    Ok(())
}

fn is_archived(kind: ChannelType) -> bool {
    kind.is_thread()
        || matches!(
            kind,
            ChannelType::GuildText | ChannelType::GuildAnnouncement | ChannelType::GuildVoice
        )
}

async fn is_wanted(heard: &Heard, guild: u64, channel: u64, kind: Option<ChannelType>) -> bool {
    let settings = kept_settings::of(&heard.engine, &guild.to_string()).await;
    let Some(settings) = settings.filter(|settings| settings.is_archiving()) else {
        return false;
    };
    let place = places::counted_in(channel, kind).await;
    settings.archives(channel, place)
}

pub async fn on_edit(heard: &Heard) -> Result<(), Failed> {
    let Event::MessageUpdate(message) = &heard.event else {
        return Ok(());
    };
    let Some(guild) = message.guild_id else {
        return Ok(());
    };
    if !is_wanted(heard, guild.get(), message.channel_id.get(), None).await {
        return Ok(());
    }
    let db = &heard.engine.db;
    // The message itself may still wait.
    WAITING.write(db).await;
    Entity::update_many()
        .col_expr(Column::Content, Expr::value(message.content.as_str()))
        .col_expr(
            Column::EmbedCount,
            Expr::value(row::many(message.embeds.len())),
        )
        .col_expr(Column::EditedAt, Expr::value(now()))
        .filter(Column::MessageId.eq(message.id.to_string()))
        .exec(db)
        .await?;
    Ok(())
}

/// Even where nothing is archived any more: it may have been.
pub async fn on_deletion(heard: &Heard) -> Result<(), Failed> {
    let ids: Vec<String> = match &heard.event {
        Event::MessageDelete(deleted) => vec![deleted.id.to_string()],
        Event::MessageDeleteBulk(deleted) => deleted.ids.iter().map(ToString::to_string).collect(),
        _ => return Ok(()),
    };
    if ids.is_empty() {
        return Ok(());
    }
    let db = &heard.engine.db;
    WAITING.write(db).await;
    Entity::update_many()
        .col_expr(Column::DeletedAt, Expr::value(now()))
        .filter(Column::MessageId.is_in(ids))
        .filter(Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(())
}

pub async fn write_before_stop(db: &ADb) {
    WAITING.write(db).await;
}
