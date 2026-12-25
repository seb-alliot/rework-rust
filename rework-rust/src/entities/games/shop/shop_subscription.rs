use runique::prelude::*;

model! {
    ShopSubscription,
    table: "shop_subscriptions",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        ShopSubscriptionStatus as "ShopSubscriptionStatus": [
            Active = "ACTIVE",
            Grace = "GRACE",
            Ended = "ENDED",
        ],
    },
    {
        guild_id: text [required],
        offer_id: Pk [required],
        user_id: text [required],
        role_id: text [required],

        price: int [required],
        period_days: int [required],
        status: choice [enum(ShopSubscriptionStatus), default: "ACTIVE"],
        next_charge_at: timestamp [required],
        grace_until: timestamp [nullable],
        // Le membre a résilié : le rôle reste jusqu'à la fin de la période payée.
        cancel_at_period_end: bool [default: false],
        ended_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: ShopOffer via offer_id [cascade, cascade] as "shop_subscriptions_offerId_fkey",
    },
    meta: {
        unique_together: [
            (offer_id, user_id) as "shop_subscriptions_member_key",
        ],
        indexes: [
            (status, next_charge_at) as "shop_subscriptions_status_nextChargeAt_idx",
            (guild_id, user_id) as "shop_subscriptions_guildId_userId_idx",
        ],
    },
}
