use runique::prelude::*;

// Fréquentation, agrégée par jour, sans cookie ni identifiant. `dimension`
// vaut "all", "path", "referrer" ou "device" ; `key` porte la valeur.
model! {
    SiteDailyStat,
    table: "site_daily_stats",
    pk: id => Pk,
    {
        site_id: text [required],
        guild_id: text [required],
        date_key: text [required],
        dimension: text [required],
        key: text [default: ""],
        views: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        unique_together: [(site_id, date_key, dimension, key)],
        indexes: [(guild_id, date_key)],
    },
}
