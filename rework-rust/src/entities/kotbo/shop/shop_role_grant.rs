use runique::prelude::*;

// Rôle acheté pour une durée : retiré à l'échéance. Un rachat prolonge la
// ligne en cours plutôt que d'en ouvrir une seconde.
model! {
    ShopRoleGrant,
    table: "shop_role_grants",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        role_id: text [required],
        order_id: text [nullable],

        expires_at: timestamp_tz [required],
        removed_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, user_id, role_id),
            (removed_at, expires_at),
        ],
    },
}
