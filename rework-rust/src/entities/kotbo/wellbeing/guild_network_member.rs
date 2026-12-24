use runique::prelude::*;

model! {
    GuildNetworkMember,
    table: "guild_network_members",
    columns: camelCase,
    pk: id => Pk,
    {
        network_id: Pk [required],
        guild_id: text [required],
        // PRIMARY | MEMBER
        role: text [default: "MEMBER"],
        added_by_id: text [required],
        added_at: timestamp [auto_now],
        // Groups this guild keeps for itself (see SYNC_GROUPS, networkScope.ts).
        local_groups: array(text) [default: []],
    },
    relations: {
        belongs_to: GuildNetwork via network_id [cascade, cascade] as "guild_network_members_networkId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "guild_network_members_guildId_fkey",
    },
    meta: {
        unique_together: [
            (network_id, guild_id) as "guild_network_members_networkId_guildId_key",
        ],
        indexes: [
            (guild_id) as "guild_network_members_guildId_idx",
        ],
    },
}
