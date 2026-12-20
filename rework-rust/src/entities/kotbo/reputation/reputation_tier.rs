use runique::prelude::*;

// Palier : à `threshold` points de réputation reçus, le membre reçoit `roleId`.
// Les paliers se cumulent : atteindre le troisième ne retire pas les deux premiers.
model! {
    ReputationTier,
    table: "reputation_tiers",
    pk: id => Pk,
    {
        guild_id: text [required],
        threshold: int [required],
        role_id: text [required],

        config_id: Pk [required],
    },
    relations: {
        belongs_to: ReputationConfig via config_id [cascade],
    },
    meta: {
        unique_together: [
            (guild_id, threshold),
            (guild_id, role_id),
        ],
    },
}
