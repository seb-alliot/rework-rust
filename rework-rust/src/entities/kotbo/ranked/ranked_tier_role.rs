use runique::prelude::*;

// Rôle Discord attaché à un palier. Séparé de l'échelle (JSON) parce qu'un
// rôle est une ressource Discord qui peut disparaître indépendamment.
model! {
    RankedTierRole,
    table: "ranked_tier_roles",
    pk: id => Pk,
    {
        guild_id: text [required],
        tier_key: text [required],
        role_id: text [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, tier_key)],
    },
}
