use runique::prelude::*;

model! {
    ChannelLinkGroupThread,
    table: "channel_link_group_threads",
    pk: id => Pk,
    {
        group_id: Pk [required],
        source_thread_id: text [required],
        source_guild_id: text [required],
        source_channel_id: text [required],
        relayed_thread_id: text [required],
        relayed_guild_id: text [required],
        relayed_channel_id: text [required],
        webhook_id: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: ChannelLinkGroup via group_id [cascade],
    },
    meta: {
        unique_together: [(group_id, source_thread_id, relayed_channel_id) as "channel_link_group_threads_origin_dest_key"],
        indexes: [
            (group_id, source_thread_id),
            (group_id, relayed_thread_id),
        ],
    },
}
