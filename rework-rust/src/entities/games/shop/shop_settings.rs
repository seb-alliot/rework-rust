use runique::prelude::*;

model! {
    ShopSettings,
    table: "shop_settings",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: true],
        // Salon où tombent les commandes à valider, et journal de toutes les ventes.
        approval_channel_id: text [nullable],
        log_channel_id: text [nullable],
        // Jours de grâce d'un abonnement impayé avant le retrait du rôle.
        grace_days: int [default: 3],

        // Boutique web publique personnalisable (/boutique)
        web_shop_enabled: bool [default: false],
        web_shop_title: text [nullable],
        web_shop_description: text [nullable],
        web_shop_accent_color: text [nullable],
        web_shop_banner_url: text [nullable],
        web_shop_custom_css: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
}
