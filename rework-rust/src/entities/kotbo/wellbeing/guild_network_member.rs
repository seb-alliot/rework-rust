use runique::prelude::*;

model! {
    GuildNetworkMember,
    table: "guild_network_members",
    pk: id => Pk,
    {
        network_id: Pk [required],
        guild_id: text [required],
        // PRIMARY | MEMBER
        role: text [default: "MEMBER"],
        added_by_id: text [required],
        added_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: GuildNetwork via network_id [cascade],
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(network_id, guild_id)],
        indexes: [(guild_id)],
    },
}
