use runique::prelude::*;

// An attacker driven back during the siege of a town.
model! {
    ArchipelagoRaidHit,
    table: "archipelago_raid_hits",
    columns: camelCase,
    pk: id => Pk,
    {
        sea_id: Pk [required],
        // Day of the siege, "2026-12-22"
        day: text [required],
        user_id: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: ArchipelagoSea via sea_id [cascade, cascade] as "archipelago_raid_hits_seaId_fkey",
    },
    meta: {
        indexes: [
            (sea_id, day) as "archipelago_raid_hits_seaId_day_idx",
            (user_id) as "archipelago_raid_hits_userId_idx",
        ],
    },
}
