use runique::prelude::*;

model! {
    ChannelLinkMessage,
    table: "channel_link_messages",
    columns: camelCase,
    pk: id => Pk,
    {
        channel_link_id: text [required],
        source_message_id: text [required],
        source_channel_id: text [required],
        relayed_message_id: text [required],
        relayed_channel_id: text [required],
        webhook_id: text [nullable],

        created_at: timestamp [auto_now],
    },
    meta: {
        unique_together: [
            (channel_link_id, source_message_id) as "channel_link_messages_channelLinkId_sourceMessageId_key",
        ],
        indexes: [
            (source_channel_id, source_message_id) as "channel_link_messages_sourceChannelId_sourceMessageId_idx",
            (relayed_channel_id, relayed_message_id) as "channel_link_messages_relayedChannelId_relayedMessageId_idx",
            (created_at) as "channel_link_messages_createdAt_idx",
        ],
    },
}
