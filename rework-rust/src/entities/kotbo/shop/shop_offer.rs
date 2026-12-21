use runique::prelude::*;

model! {
    ShopOffer,
    table: "shop_offers",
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
    },
    {
        guild_id: text [required],

        kind: choice [enum(ShopOfferKind), required],
        name: text [required],
        description: text [default: ""],
        image_url: text [nullable],
        category: text [nullable],
        price: int [required],

        // ROLE et SUBSCRIPTION : rôle donné. `durationDays` : durée d'un rôle
        // temporaire (null = permanent) ou période d'un abonnement.
        role_id: text [nullable],
        duration_days: int [nullable],
        // ITEM : objet RPG donné. `quantity` : exemplaires (ITEM) ou points (XP).
        item_id: text [nullable],
        quantity: int [default: 1],

        // Règles. `stock` : exemplaires restants (null = illimité) ; `perMemberLimit` :
        // achats par bénéficiaire, en attente compris.
        stock: int [nullable],
        per_member_limit: int [nullable],
        required_role_ids: array(text) [nullable, default: []],
        min_level: int [default: 0],
        requires_approval: bool [default: false],
        giftable: bool [default: true],
        enabled: bool [default: true],
        sort_order: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        has_many: ShopOrder via offer_id as orders,
        has_many: ShopSubscription via offer_id as subscriptions,
    },
    meta: {
        indexes: [
            (guild_id, enabled) as "shop_offers_guildId_enabled_idx",
        ],
    },
}
