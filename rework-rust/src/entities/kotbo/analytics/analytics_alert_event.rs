use runique::prelude::*;

// Déclenchements d'alerte, pour l'historique affiché dans Analytics.
model! {
    AnalyticsAlertEvent,
    table: "analytics_alert_events",
    pk: id => Pk,
    {
        guild_id: text [required],
        rule_id: Pk [required],
        period_key: text [required],
        value: float [required],
        baseline: float [nullable],
        delivered: bool [default: true],

        triggered_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: AnalyticsAlertRule via rule_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, triggered_at),
            (rule_id, triggered_at),
        ],
    },
}
