use runique::prelude::*;

// Alerte sur seuil d'Analytics : « préviens-moi si l'activité baisse de 30 % »,
// « si un salon dépasse 200 messages par heure ». Évaluée par le cron
// analytics-alerts ; envoyée dans un salon et/ou en MP aux membres choisis.
model! {
    AnalyticsAlertRule,
    table: "analytics_alert_rules",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        // messages | voiceMinutes | activeMembers | joins | leaves | netJoins | sanctions | channelRate | unansweredRate
        metric: text [required],
        // drop_pct | rise_pct | above | below
        condition: text [required],
        threshold: float [required],
        // hour | day | week
        window: text [required],
        // pour channelRate (et pour restreindre messages à un salon)
        channel_id: text [nullable],

        notify_channel_id: text [nullable],
        notify_user_ids: json [default: "[]"],
        enabled: bool [default: true],
        cooldown_hours: int [default: 24],

        // dernière période évaluée, pour ne pas réévaluer
        last_period_key: text [nullable],
        last_triggered_at: timestamp_tz [nullable],
        created_by_id: text [required],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: AnalyticsAlertEvent via rule_id as events,
    },
    meta: {
        indexes: [
            (guild_id),
            (enabled),
        ],
    },
}
