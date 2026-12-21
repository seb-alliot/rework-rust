use runique::prelude::*;

model! {
    ChannelLinkGroupMember,
    table: "channel_link_group_members",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        ChannelLinkMemberMode as "ChannelLinkMemberMode": [
            Both = "BOTH",
            SendOnly = "SEND_ONLY",
            ReceiveOnly = "RECEIVE_ONLY",
        ],
        ChannelLinkRelayMode as "ChannelLinkRelayMode": [
            Webhook = "WEBHOOK",
            Embed = "EMBED",
        ],
    },
    {
        group_id: Pk [required],
        guild_id: text [required],
        channel_id: text [required],

        mode: choice [enum(ChannelLinkMemberMode), default: "BOTH"],
        relay_mode: choice [enum(ChannelLinkRelayMode), default: "WEBHOOK"],

        webhook_id: text [nullable],

        enabled: bool [default: true],

        added_by_user_id: text [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: ChannelLinkGroup via group_id [cascade, cascade] as "channel_link_group_members_groupId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "channel_link_group_members_guildId_fkey",
    },
    meta: {
        unique_together: [
            (group_id, guild_id, channel_id) as "channel_link_group_members_groupId_guildId_channelId_key",
        ],
        indexes: [
            (guild_id, channel_id) as "channel_link_group_members_guildId_channelId_idx",
            (group_id) as "channel_link_group_members_groupId_idx",
        ],
    },
}
