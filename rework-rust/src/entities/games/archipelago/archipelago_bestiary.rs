use runique::prelude::*;

// What a member defeated, sea after sea.
model! {
    ArchipelagoBestiary,
    table: "archipelago_bestiaries",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],
        // Victories over each creature: { "KRAKEN": 2, "CORSAIR": 14 }
        kills: json_binary [default: "{}"],

        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "archipelago_bestiaries_guildId_fkey",
    },
    meta: {
        indexes: [
            (user_id) as "archipelago_bestiaries_userId_idx",
        ],
    },
}
