use runique::prelude::*;

model! {
    DashboardTelemetryDailyStat,
    table: "dashboard_telemetry_daily_stats",
    pk: id => Pk,
    {
        // YYYY-MM-DD (UTC)
        date_key: text [required],
        // "" hors serveur
        guild_id: text [required],
        // gabarit normalisé, sans identifiant : /security/sanctions
        page: text [required],
        tab: text [default: ""],
        // featureKey de la page (pages.ts)
        feature: text [default: ""],
        // page_view, page_time, save, api_error…
        event: text [required],
        // précision de l'événement : source, appareil, type d'erreur…
        dimension: text [default: ""],

        count: int [default: 0],
        // Somme d'une valeur mesurée (millisecondes le plus souvent) ; la moyenne
        // se lit valueSum / count.
        value_sum: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        unique_together: [(date_key, guild_id, page, tab, feature, event, dimension) as "dashboard_telemetry_daily_stats_key"],
        indexes: [
            (event, date_key),
            (guild_id, date_key),
        ],
    },
}
