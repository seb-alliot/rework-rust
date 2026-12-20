use runique::prelude::*;

model! {
    ChannelLinkMessage,
    table: "channel_link_messages",
    pk: id => Pk,
    {
        channel_link_id: text [required],
        source_message_id: text [required],
        source_channel_id: text [required],
        relayed_message_id: text [required],
        relayed_channel_id: text [required],
        webhook_id: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    meta: {
        unique_together: [(channel_link_id, source_message_id)],
        indexes: [
            (source_channel_id, source_message_id),
            (relayed_channel_id, relayed_message_id),
            (created_at),
        ],
    },
}
