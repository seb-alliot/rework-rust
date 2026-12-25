use runique::prelude::*;

model! {
    ShopPromoCode,
    table: "shop_promo_codes",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        code: text [required],
        // Remise en pourcentage ou en montant fixe (l'un des deux).
        percent_off: int [nullable],
        amount_off: int [nullable],
        max_uses: int [nullable],
        uses: int [default: 0],
        // Offres concernées ; vide = toute la boutique.
        offer_ids: array(text) [nullable, default: []],
        expires_at: timestamp [nullable],
        enabled: bool [default: true],

        created_at: timestamp [auto_now],
    },
    meta: {
        unique_together: [
            (guild_id, code) as "shop_promo_codes_code_key",
        ],
    },
}
