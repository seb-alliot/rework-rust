use runique::prelude::*;

model! {
    ChannelLinkGroup,
    table: "channel_link_groups",
    columns: camelCase,
    pk: id => Pk,
    {
        name: text [nullable],

        // Le serveur qui porte le pont : c'est sa licence qui l'autorise, et c'est
        // depuis son dashboard qu'il se configure.
        owner_guild_id: text [required],

        relay_text: bool [default: true],
        relay_images: bool [default: true],
        relay_embeds: bool [default: false],
        relay_reactions: bool [default: false],
        relay_edits: bool [default: true],
        relay_deletes: bool [default: true],
        relay_threads: bool [default: false],
        relay_polls: bool [default: false],
        relay_pins: bool [default: true],

        update_topic: bool [default: true],

        enabled: bool [default: true],

        created_by_user_id: text [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via owner_guild_id [cascade, cascade] as "channel_link_groups_ownerGuildId_fkey",
        has_many: ChannelLinkInvite via group_id as invites,
        has_many: ChannelLinkGroupMember via group_id as members,
        has_many: ChannelLinkGroupMessage via group_id as messages,
        has_many: ChannelLinkGroupThread via group_id as threads,
        has_many: ChannelLinkGroupDailyStat via group_id as stats,
    },
    meta: {
        indexes: [
            (owner_guild_id) as "channel_link_groups_ownerGuildId_idx",
            (enabled) as "channel_link_groups_enabled_idx",
        ],
    },
}
