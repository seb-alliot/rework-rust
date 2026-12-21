use runique::prelude::*;

// Rôle acheté pour une durée : retiré à l'échéance. Un rachat prolonge la
// ligne en cours plutôt que d'en ouvrir une seconde.
model! {
    ShopRoleGrant,
    table: "shop_role_grants",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        role_id: text [required],
        order_id: text [nullable],

        expires_at: timestamp [required],
        removed_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, user_id, role_id) as "shop_role_grants_guildId_userId_roleId_idx",
            (removed_at, expires_at) as "shop_role_grants_removedAt_expiresAt_idx",
        ],
    },
}
