use runique::prelude::*;

// A hit given to a kraken: its bounty is shared by them.
model! {
    ArchipelagoKrakenHit,
    table: "archipelago_kraken_hits",
    columns: camelCase,
    pk: id => Pk,
    {
        sea_id: Pk [required],
        // Rank of the kraken in the sea
        kraken: int [required],
        // Empty for the hits given before they were attributed
        user_id: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: ArchipelagoSea via sea_id [cascade, cascade] as "archipelago_kraken_hits_seaId_fkey",
    },
    meta: {
        indexes: [
            (sea_id) as "archipelago_kraken_hits_seaId_idx",
            (user_id) as "archipelago_kraken_hits_userId_idx",
        ],
    },
}
