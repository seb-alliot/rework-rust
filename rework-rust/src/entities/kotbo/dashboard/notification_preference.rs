use runique::prelude::*;

// Grille « famille × canal » d'une personne, valable sur tous ses serveurs.
// Sans ligne : DEFAULT_NOTIFICATION_CHANNEL_PREFS (dashboard + MP).
model! {
    NotificationPreference,
    table: "notification_preferences",
    pk: id => Pk,
    {
        user_id: text [required],
        category: text [required],
        dashboard: bool [default: true],
        dm: bool [default: true],
        // MP remplacés par un résumé quotidien
        digest: bool [default: false],

        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        unique_together: [(user_id, category)],
    },
}
