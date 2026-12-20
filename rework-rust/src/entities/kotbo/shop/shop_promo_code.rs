use runique::prelude::*;

model! {
    ShopPromoCode,
    table: "shop_promo_codes",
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
        offer_ids: json [default: "[]"],
        expires_at: timestamp_tz [nullable],
        enabled: bool [default: true],

        created_at: timestamp_tz [auto_now],
    },
    meta: {
        unique_together: [(guild_id, code)],
    },
}
