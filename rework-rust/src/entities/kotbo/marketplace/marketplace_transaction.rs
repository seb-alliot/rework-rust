use runique::prelude::*;

model! {
    MarketplaceTransaction,
    table: "marketplace_transactions",
    pk: id => Pk,
    {
        guild_id: text [required],
        listing_id: Pk [required, unique],
        seller_id: text [required],
        buyer_id: text [required],
        item_id: text [required],

        quantity: int [required],
        // Prix final payé
        price: int [required],
        // Niveau de forge vendu : le prix moyen proposé à la mise en vente compare les ventes
        // d'un même objet au même niveau.
        upgrade: int [default: 0],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: MarketplaceListing via listing_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, seller_id),
            (guild_id, buyer_id),
            (guild_id, created_at),
            (guild_id, item_id, created_at),
        ],
    },
}
