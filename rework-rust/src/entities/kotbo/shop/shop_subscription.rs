use runique::prelude::*;

model! {
    ShopSubscription,
    table: "shop_subscriptions",
    pk: id => Pk,
    enums: {
        ShopSubscriptionStatus: [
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
        next_charge_at: timestamp_tz [required],
        grace_until: timestamp_tz [nullable],
        // Le membre a résilié : le rôle reste jusqu'à la fin de la période payée.
        cancel_at_period_end: bool [default: false],
        ended_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: ShopOffer via offer_id [cascade],
    },
    meta: {
        unique_together: [(offer_id, user_id)],
        indexes: [
            (status, next_charge_at),
            (guild_id, user_id),
        ],
    },
}
