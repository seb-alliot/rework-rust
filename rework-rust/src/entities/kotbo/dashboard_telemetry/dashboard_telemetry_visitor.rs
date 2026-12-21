use runique::prelude::*;

// Un visiteur (hash du jour) vu sur une portée : "all", "page:/x" ou
// "feature:x". Les uniques se comptent par jour ; sur une période, on lit des
// visiteurs-jours, jamais une personne suivie d'un jour à l'autre.
model! {
    DashboardTelemetryVisitor,
    table: "dashboard_telemetry_visitors",
    columns: camelCase,
    pk: id => Pk,
    {
        date_key: text [required],
        guild_id: text [required],
        scope: text [required],
        visitor_hash: text [required],

        created_at: timestamp [auto_now],
    },
    meta: {
        unique_together: [
            (date_key, guild_id, scope, visitor_hash) as "dashboard_telemetry_visitors_key",
        ],
        indexes: [
            (date_key, scope) as "dashboard_telemetry_visitors_dateKey_scope_idx",
        ],
    },
}
