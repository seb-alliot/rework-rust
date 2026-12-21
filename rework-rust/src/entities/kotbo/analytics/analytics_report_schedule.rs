use runique::prelude::*;

// Rapport d'Analytics envoyé à intervalle régulier dans un salon et/ou en MP.
model! {
    AnalyticsReportSchedule,
    table: "analytics_report_schedules",
    columns: camelCase,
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
        user_ids: array(text) [nullable, default: []],
        sections: array(text) [nullable, default: []],
        enabled: bool [default: true],

        next_run_at: timestamp [required],
        last_sent_at: timestamp [nullable],
        created_by_id: text [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "analytics_report_schedules_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "analytics_report_schedules_guildId_idx",
            (enabled, next_run_at) as "analytics_report_schedules_enabled_nextRunAt_idx",
        ],
    },
}
