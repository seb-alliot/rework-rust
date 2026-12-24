use runique::prelude::*;

// First member to have sighted an island: their name stays on it.
model! {
    ArchipelagoDiscovery,
    table: "archipelago_discoveries",
    columns: camelCase,
    pk: id => Pk,
    {
        sea_id: Pk [required],
        island_id: int [required],
        user_id: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: ArchipelagoSea via sea_id [cascade, cascade] as "archipelago_discoveries_seaId_fkey",
    },
    meta: {
        unique_together: [
            (sea_id, island_id) as "archipelago_discoveries_seaId_islandId_key",
        ],
        indexes: [
            (user_id) as "archipelago_discoveries_userId_idx",
        ],
    },
}
