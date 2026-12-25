use runique::prelude::*;

// Déclenchements d'alerte, pour l'historique affiché dans Analytics.
model! {
    AnalyticsAlertEvent,
    table: "analytics_alert_events",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        rule_id: Pk [required],
        period_key: text [required],
        value: float [required],
        baseline: float [nullable],
        delivered: bool [default: true],

        triggered_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: AnalyticsAlertRule via rule_id [cascade, cascade] as "analytics_alert_events_ruleId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, triggered_at) as "analytics_alert_events_guildId_triggeredAt_idx",
            (rule_id, triggered_at) as "analytics_alert_events_ruleId_triggeredAt_idx",
        ],
    },
}
