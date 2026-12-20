use runique::prelude::*;

model! {
    WidgetSubscription,
    table: "widget_subscriptions",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        enabled: bool [default: true],

        // Token secret (lecture seule) pour les widgets externes : Scriptable (iOS),
        // KWGT (Android) et le widget Windows 11/Edge de la PWA.
        token: text [nullable, unique],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
        indexes: [(guild_id)],
    },
}
