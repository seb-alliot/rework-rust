use runique::prelude::*;

model! {
    GuildNetwork,
    table: "guild_networks",
    columns: camelCase,
    pk: id => Pk,
    {
        name: text [required],
        owner_user_id: text [required],
        plan_key: text [default: "NETWORK_ASSOC"],
        max_guilds: int [default: 5],
        billing_status: text [default: "ACTIVE"],
        stripe_subscription_id: text [nullable],
        notes: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        has_many: GuildNetworkMember via network_id as members,
    },
    meta: {
        indexes: [
            (owner_user_id) as "guild_networks_ownerUserId_idx",
        ],
    },
}
