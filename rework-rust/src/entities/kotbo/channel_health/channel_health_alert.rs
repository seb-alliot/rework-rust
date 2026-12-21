use runique::prelude::*;

model! {
    ChannelHealthAlert,
    table: "channel_health_alerts",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        ChannelHealthAlertType as "ChannelHealthAlertType": [
            SplitSuggested = "SPLIT_SUGGESTED",
            SplitAuto = "SPLIT_AUTO",
            ArchiveSuggested = "ARCHIVE_SUGGESTED",
            ArchiveAuto = "ARCHIVE_AUTO",
            MergeSuggested = "MERGE_SUGGESTED",
        ],
        ChannelHealthAlertStatus as "ChannelHealthAlertStatus": [
            Pending = "PENDING",
            Applied = "APPLIED",
            Dismissed = "DISMISSED",
            Expired = "EXPIRED",
        ],
    },
    {
        guild_id: text [required],
        channel_id: text [required],
        channel_name: text [nullable],

        kind: choice [enum(ChannelHealthAlertType), required, column: "type"],
        status: choice [enum(ChannelHealthAlertStatus), default: "PENDING"],

        // Métriques qui ont déclenché l'alerte
        avg_msg_per_hour: float [default: 0],
        avg_msg_per_day: float [default: 0],
        unique_users_avg: float [default: 0],
        peak_hour: int [nullable],
        // jours
        analysis_period: int [default: 14],

        // Score de confiance (0-100)
        confidence: int [default: 50],

        // Détails du diagnostic
        reason: text [nullable],
        details: json_binary [nullable],

        // Salon suggéré pour fusion (merge)
        merge_target_channel_id: text [nullable],
        merge_target_channel_name: text [nullable],

        // Salon créé (split auto) ou archivé
        result_channel_id: text [nullable],

        // Qui a traité l'alerte
        resolved_by: text [nullable],
        resolved_at: timestamp [nullable],
        resolved_note: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "channel_health_alerts_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, status) as "channel_health_alerts_guildId_status_idx",
            (guild_id, channel_id) as "channel_health_alerts_guildId_channelId_idx",
            (guild_id, created_at) as "channel_health_alerts_guildId_createdAt_idx",
        ],
    },
}
