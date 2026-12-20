use runique::prelude::*;

// Rapport d'Analytics envoyé à intervalle régulier dans un salon et/ou en MP.
model! {
    AnalyticsReportSchedule,
    table: "analytics_report_schedules",
    pk: id => Pk,
    {
        guild_id: text [required],
        // weekly | monthly
        frequency: text [required],
        // 0 = dimanche, pour weekly
        weekday: int [default: 1],
        // 1-28, pour monthly
        month_day: int [default: 1],
        // heure locale du serveur
        hour: int [default: 9],
        channel_id: text [nullable],
        user_ids: json [default: "[]"],
        sections: json [default: "[]"],
        enabled: bool [default: true],

        next_run_at: timestamp_tz [required],
        last_sent_at: timestamp_tz [nullable],
        created_by_id: text [required],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id),
            (enabled, next_run_at),
        ],
    },
}
