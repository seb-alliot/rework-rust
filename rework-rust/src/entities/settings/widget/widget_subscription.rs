use runique::prelude::*;

model! {
    WidgetSubscription,
    table: "widget_subscriptions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        enabled: bool [default: true],

        // Token secret (lecture seule) pour les widgets externes : Scriptable (iOS),
        // KWGT (Android) et le widget Windows 11/Edge de la PWA.
        token: text [nullable, unique],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "widget_subscriptions_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "widget_subscriptions_guildId_userId_key",
        ],
        indexes: [
            (guild_id) as "widget_subscriptions_guildId_idx",
        ],
    },
}
