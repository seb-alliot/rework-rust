use runique::prelude::*;

model! {
    MarketplaceTransaction,
    table: "marketplace_transactions",
    columns: camelCase,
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
        // Kept from the seller; unknown for the sales older than this column.
        tax: int [nullable],
        // Niveau de forge vendu : le prix moyen proposé à la mise en vente compare les ventes
        // d'un même objet au même niveau.
        upgrade: int [default: 0],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "marketplace_transactions_guildId_fkey",
        belongs_to: MarketplaceListing via listing_id [cascade, cascade] as "marketplace_transactions_listingId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, seller_id) as "marketplace_transactions_guildId_sellerId_idx",
            (guild_id, buyer_id) as "marketplace_transactions_guildId_buyerId_idx",
            (guild_id, created_at) as "marketplace_transactions_guildId_createdAt_idx",
            (guild_id, item_id, created_at) as "marketplace_transactions_guildId_itemId_createdAt_idx",
        ],
    },
}
