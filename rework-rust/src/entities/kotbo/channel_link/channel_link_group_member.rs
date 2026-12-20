use runique::prelude::*;

model! {
    ChannelLinkGroupMember,
    table: "channel_link_group_members",
    pk: id => Pk,
    enums: {
        ChannelLinkGroupMemberChannelLinkMemberMode: [
            Both = "BOTH",
            SendOnly = "SEND_ONLY",
            ReceiveOnly = "RECEIVE_ONLY",
        ],
        ChannelLinkGroupMemberChannelLinkRelayMode: [
            Webhook = "WEBHOOK",
            Embed = "EMBED",
        ],
    },
    {
        group_id: Pk [required],
        guild_id: text [required],
        channel_id: text [required],

        mode: choice [enum(ChannelLinkGroupMemberChannelLinkMemberMode), default: "BOTH"],
        relay_mode: choice [enum(ChannelLinkGroupMemberChannelLinkRelayMode), default: "WEBHOOK"],

        webhook_id: text [nullable],

        enabled: bool [default: true],

        added_by_user_id: text [required],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: ChannelLinkGroup via group_id [cascade],
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(group_id, guild_id, channel_id)],
        indexes: [
            (guild_id, channel_id),
            (group_id),
        ],
    },
}
