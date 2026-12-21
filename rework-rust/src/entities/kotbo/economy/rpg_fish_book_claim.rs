use runique::prelude::*;

// Palier du carnet déjà versé à un joueur. L'unicité empêche de toucher deux fois le même.
model! {
    RpgFishBookClaim,
    table: "rpg_fishbook_claims",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        tier: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: RpgProfile via (guild_id, user_id) to (guild_id, user_id) [cascade, cascade] as "rpg_fishbook_claims_guildId_userId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id, tier) as "rpg_fishbook_claims_guildId_userId_tier_key",
        ],
    },
}
