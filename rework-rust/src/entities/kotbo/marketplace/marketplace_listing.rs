use runique::prelude::*;

model! {
    MarketplaceListing,
    table: "marketplace_listings",
    pk: id => Pk,
    enums: {
        ListingType: [
            FixedPrice = "FIXED_PRICE",
            Auction = "AUCTION",
        ],
        ListingStatus: [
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
        enchants: json [default: "[]"],

        kind: choice [enum(ListingType), default: "FIXED_PRICE"],
        status: choice [enum(ListingStatus), default: "ACTIVE"],

        // Prix fixe ou prix de départ pour enchères
        price: int [required],
        // Enchère actuelle
        current_bid: int [nullable],
        // Dernier enchérisseur
        bidder_id: text [nullable],

        expires_at: timestamp_tz [required],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: MarketplaceTransaction via listing_id as transactions,
    },
    meta: {
        indexes: [
            (guild_id, status),
            (guild_id, seller_id),
            (guild_id, expires_at),
        ],
    },
}
