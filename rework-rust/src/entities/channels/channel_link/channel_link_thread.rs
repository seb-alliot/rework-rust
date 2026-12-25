use runique::prelude::*;

model! {
    ChannelLinkThread,
    table: "channel_link_threads",
    columns: camelCase,
    pk: id => Pk,
    {
        channel_link_id: text [required],
        source_thread_id: text [required],
        source_guild_id: text [required],
        relayed_thread_id: text [required],
        relayed_guild_id: text [required],
        webhook_id: text [nullable],

        created_at: timestamp [auto_now],
    },
    meta: {
        unique_together: [
            (channel_link_id, source_thread_id) as "channel_link_threads_channelLinkId_sourceThreadId_key",
        ],
        indexes: [
            (channel_link_id, relayed_thread_id) as "channel_link_threads_channelLinkId_relayedThreadId_idx",
        ],
    },
}
