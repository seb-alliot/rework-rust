use runique::prelude::*;

// Doubloons of a member, the currency of the game. Outlives the seas.
model! {
    ArchipelagoPurse,
    table: "archipelago_purses",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],
        doubloons: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "archipelago_purses_guildId_fkey",
    },
    meta: {
        indexes: [
            (user_id) as "archipelago_purses_userId_idx",
        ],
    },
}
