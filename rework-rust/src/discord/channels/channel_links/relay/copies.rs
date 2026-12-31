//! Which copy is whose, kept for the bridges that edit, delete, react or pin.
use runique::{aliases::ADb, prelude::*, sea_orm::Condition};

use super::destinations::Destination;
use base_database::db::create_or_change;
use entities_channels::channel_link_group_message as copy;
use guild_channels::bridges::channel_links::kept_bridges::KeptBridge;

/// A message in its channel.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub channel_id: &'a str,
    pub message_id: &'a str,
}

/// Written through a webhook, or by the bot.
pub struct Written {
    pub message_id: String,
    pub webhook_id: Option<String>,
}

/// Remembers the copy of `source`; the message went anyway when that fails.
pub async fn save(
    db: &ADb,
    bridge: &KeptBridge,
    source: Place<'_>,
    to: &Destination,
    written: Written,
) {
    if !bridge.keeps_copies() {
        return;
    }
    let row = copy::ActiveModel {
        group_id: Set(bridge.id.clone()),
        source_message_id: Set(source.message_id.to_string()),
        source_channel_id: Set(source.channel_id.to_string()),
        relayed_message_id: Set(written.message_id),
        relayed_channel_id: Set(to.channel_id.clone()),
        relayed_guild_id: Set(to.guild_id.clone()),
        webhook_id: Set(written.webhook_id),
        ..Default::default()
    };
    let key = [
        copy::Column::GroupId,
        copy::Column::SourceMessageId,
        copy::Column::RelayedChannelId,
    ];
    if let Err(error) = create_or_change(db, row, &key).await {
        tracing::warn!(%error, bridge = bridge.id, "copie d'un message non retenue");
    }
}

pub async fn of_source(
    db: &ADb,
    bridge_id: &str,
    source: Place<'_>,
) -> Result<Vec<copy::Model>, DbErr> {
    search!(copy::Entity =>
        GroupId eq bridge_id,
        SourceMessageId eq source.message_id,
        SourceChannelId eq source.channel_id)
    .all(db)
    .await
}

/// The message and all its copies, by channel, whichever of them `place` is; none when the
/// bridge doesn't know it.
pub async fn everywhere(
    db: &ADb,
    bridge_id: &str,
    place: Place<'_>,
) -> Result<HashMap<String, String>, DbErr> {
    let is_source = Condition::all()
        .add(copy::Column::SourceMessageId.eq(place.message_id))
        .add(copy::Column::SourceChannelId.eq(place.channel_id));
    let is_copy = Condition::all()
        .add(copy::Column::RelayedMessageId.eq(place.message_id))
        .add(copy::Column::RelayedChannelId.eq(place.channel_id));
    let known = search!(copy::Entity => GroupId eq bridge_id)
        .filter(Condition::any().add(is_source).add(is_copy))
        .first(db)
        .await?;
    let Some(known) = known else {
        return Ok(HashMap::new());
    };
    let source = Place {
        channel_id: &known.source_channel_id,
        message_id: &known.source_message_id,
    };
    let copies = of_source(db, bridge_id, source).await?;
    let mut everywhere: HashMap<_, _> = copies
        .into_iter()
        .map(|copy| (copy.relayed_channel_id, copy.relayed_message_id))
        .collect();
    everywhere.insert(known.source_channel_id, known.source_message_id);
    Ok(everywhere)
}
