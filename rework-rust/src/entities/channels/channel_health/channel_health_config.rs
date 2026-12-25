use runique::prelude::*;

model! {
    ChannelHealthConfig,
    table: "channel_health_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],
        alert_channel_id: text [nullable],

        // Mode: NOTIFY (conseil) ou AUTO (création/archivage auto)
        // NOTIFY | AUTO
        split_mode: text [default: "NOTIFY"],
        // NOTIFY | AUTO
        archive_mode: text [default: "NOTIFY"],

        // Période d'analyse
        analysis_period_days: int [default: 14],

        // Seuils de surcharge (moyennes sur la période)
        overload_msg_per_hour: int [default: 120],
        overload_unique_users: int [default: 80],

        // Seuils de sous-utilisation
        underused_msg_per_day: int [default: 5],
        underused_unique_users: int [default: 3],
        dead_msg_per_week: int [default: 2],

        // Salons exclus de l'analyse
        excluded_channel_ids: array(text) [nullable, default: []],

        // Catégorie d'archivage
        archive_category_id: text [nullable],

        // Template de nom pour les salons split
        split_name_template: text [default: "{name}-{number}"],

        // Digest hebdomadaire
        weekly_digest_enabled: bool [default: true],
        // 0=Dim, 1=Lun, ...
        weekly_digest_day: int [default: 1],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "channel_health_configs_guildId_fkey",
    },
}
