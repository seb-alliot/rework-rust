use runique::prelude::*;

// Achat. Le nom et le prix de l'offre sont recopiés : l'historique survit à la
// suppression de l'offre.
model! {
    ShopOrder,
    table: "shop_orders",
    pk: id => Pk,
    enums: {
        ShopOrderShopOfferKind: [
            Role = "ROLE",
            Item = "ITEM",
            Xp = "XP",
            Subscription = "SUBSCRIPTION",
            Custom = "CUSTOM",
        ],
        ShopOrderStatus: [
            Pending = "PENDING",
            Completed = "COMPLETED",
            Refused = "REFUSED",
        ],
    },
    {
        guild_id: text [required],
        offer_id: Pk [nullable],

        offer_name: text [required],
        kind: choice [enum(ShopOrderShopOfferKind), required],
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
        decided_at: timestamp_tz [nullable],
        refusal_reason: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: ShopOffer via offer_id [set_null],
    },
    meta: {
        indexes: [
            (guild_id, status, created_at),
            (guild_id, buyer_id, created_at),
            (guild_id, recipient_id, created_at),
            (offer_id, recipient_id),
        ],
    },
}
