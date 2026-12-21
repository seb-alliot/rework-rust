use runique::prelude::*;

// Palier : à `threshold` points de réputation reçus, le membre reçoit `roleId`.
// Les paliers se cumulent : atteindre le troisième ne retire pas les deux premiers.
model! {
    ReputationTier,
    table: "reputation_tiers",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        threshold: int [required],
        role_id: text [required],
    },
    relations: {
        belongs_to: ReputationConfig via guild_id [cascade, cascade] as "reputation_tiers_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, threshold) as "reputation_tiers_guildId_threshold_key",
            (guild_id, role_id) as "reputation_tiers_guildId_roleId_key",
        ],
    },
}
