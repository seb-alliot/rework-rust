use runique::prelude::*;

// Correspondance message source → message relayé.
//
// Contrairement à `ChannelLinkMessage`, la clé inclut le salon de destination :
// un même message source possède désormais autant de copies que le pont compte
// de destinataires, et éditions, suppressions, réactions et épinglages doivent
// toutes les retrouver.
model! {
    ChannelLinkGroupMessage,
    table: "channel_link_group_messages",
    pk: id => Pk,
    {
        group_id: Pk [required],
        source_message_id: text [required],
        source_channel_id: text [required],
        relayed_message_id: text [required],
        relayed_channel_id: text [required],
        relayed_guild_id: text [required],
        webhook_id: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: ChannelLinkGroup via group_id [cascade],
    },
    meta: {
        unique_together: [(group_id, source_message_id, relayed_channel_id) as "channel_link_group_messages_origin_dest_key"],
        indexes: [
            (group_id, source_message_id),
            (group_id, relayed_message_id),
            (source_channel_id, source_message_id) as "idx_channel_link_group_messages_source_message_id",
            (relayed_channel_id, relayed_message_id) as "channel_link_group_messages_dest_lookup_idx",
            (created_at),
        ],
    },
}
