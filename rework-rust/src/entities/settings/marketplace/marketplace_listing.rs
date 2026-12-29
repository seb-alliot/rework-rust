use runique::prelude::*;

model! {
    MarketplaceListing,
    table: "marketplace_listings",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        ListingType as "ListingType": [
            FixedPrice = "FIXED_PRICE",
            Auction = "AUCTION",
        ],
        ListingStatus as "ListingStatus": [
            Active = "ACTIVE",
            Sold = "SOLD",
            Cancelled = "CANCELLED",
            Expired = "EXPIRED",
        ],
    },
    {
        guild_id: text [required],
        seller_id: text [required],

        // Référence RpgItem
        item_id: text [required],
        quantity: int [default: 1],

        // Progression de l'exemplaire vendu. Un exemplaire forgé ou enchanté se vend seul
        // (quantité 1) et l'acheteur le reçoit tel quel ; à zéro, ce sont des exemplaires
        // ordinaires, qui rejoignent la pile de l'acheteur.
        upgrade: int [default: 0],
        enchants: json_binary [default: "[]"],

        kind: choice [enum(ListingType), default: "FIXED_PRICE", column: "type"],
        status: choice [enum(ListingStatus), default: "ACTIVE"],

        // Prix fixe ou prix de départ pour enchères
        price: int [required],
        // Enchère actuelle
        current_bid: int [nullable],
        // Dernier enchérisseur
        bidder_id: text [nullable],
        // Buying an auction at once, when the seller offered it.
        buyout_price: int [nullable],

        expires_at: timestamp [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "marketplace_listings_guildId_fkey",
        has_many: MarketplaceTransaction via listing_id as transactions,
    },
    meta: {
        indexes: [
            (guild_id, status) as "marketplace_listings_guildId_status_idx",
            (guild_id, seller_id) as "marketplace_listings_guildId_sellerId_idx",
            (guild_id, expires_at) as "marketplace_listings_guildId_expiresAt_idx",
        ],
    },
}
