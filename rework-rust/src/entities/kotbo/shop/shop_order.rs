use runique::prelude::*;

// Achat. Le nom et le prix de l'offre sont recopiés : l'historique survit à la
// suppression de l'offre.
model! {
    ShopOrder,
    table: "shop_orders",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        ShopOfferKind as "ShopOfferKind": [
            Role = "ROLE",
            Item = "ITEM",
            Xp = "XP",
            Subscription = "SUBSCRIPTION",
            Custom = "CUSTOM",
        ],
        ShopOrderStatus as "ShopOrderStatus": [
            Pending = "PENDING",
            Completed = "COMPLETED",
            Refused = "REFUSED",
        ],
    },
    {
        guild_id: text [required],
        offer_id: Pk [nullable],

        offer_name: text [required],
        kind: choice [enum(ShopOfferKind), required],
        buyer_id: text [required],
        recipient_id: text [required],
        // Prix payé, après code promo ; `listPrice` : prix de l'offre à l'achat.
        price: int [required],
        list_price: int [required],
        promo_code_id: text [nullable],
        status: choice [enum(ShopOrderStatus), required],
        // "site", "discord" ou "renewal" (prélèvement d'abonnement).
        source: text [required],
        // Message du membre au staff (prestations), motif d'un refus.
        note: text [nullable],
        decided_by: text [nullable],
        decided_at: timestamp [nullable],
        refusal_reason: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: ShopOffer via offer_id [set_null, cascade] as "shop_orders_offerId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, status, created_at) as "shop_orders_guildId_status_createdAt_idx",
            (guild_id, buyer_id, created_at) as "shop_orders_guildId_buyerId_createdAt_idx",
            (guild_id, recipient_id, created_at) as "shop_orders_guildId_recipientId_createdAt_idx",
            (offer_id, recipient_id) as "shop_orders_offerId_recipientId_idx",
        ],
    },
}
