use runique::prelude::*;

// Fréquentation, agrégée par jour, sans cookie ni identifiant. `dimension`
// vaut "all", "path", "referrer" ou "device" ; `key` porte la valeur.
model! {
    SiteDailyStat,
    table: "site_daily_stats",
    columns: camelCase,
    pk: (site_id, date_key, dimension, key),
    {
        site_id: text [required],
        guild_id: text [required],
        date_key: text [required],
        dimension: text [required],
        key: text [default: ""],
        views: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    meta: {
        indexes: [
            (guild_id, date_key) as "site_daily_stats_guildId_dateKey_idx",
        ],
    },
}
