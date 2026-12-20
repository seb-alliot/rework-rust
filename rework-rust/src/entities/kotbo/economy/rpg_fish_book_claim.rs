use runique::prelude::*;

// Palier du carnet déjà versé à un joueur. L'unicité empêche de toucher deux fois le même.
model! {
    RpgFishBookClaim,
    table: "rpg_fishbook_claims",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        tier: text [required],
        created_at: timestamp_tz [auto_now],

        profile_id: Pk [required],
    },
    relations: {
        belongs_to: RpgProfile via profile_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id, tier)],
    },
}
