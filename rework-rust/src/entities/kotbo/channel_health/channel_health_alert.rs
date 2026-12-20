use runique::prelude::*;

model! {
    ChannelHealthAlert,
    table: "channel_health_alerts",
    pk: id => Pk,
    enums: {
        ChannelHealthAlertType: [
            SplitSuggested = "SPLIT_SUGGESTED",
            SplitAuto = "SPLIT_AUTO",
            ArchiveSuggested = "ARCHIVE_SUGGESTED",
            ArchiveAuto = "ARCHIVE_AUTO",
            MergeSuggested = "MERGE_SUGGESTED",
        ],
        ChannelHealthAlertStatus: [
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

        kind: choice [enum(ChannelHealthAlertType), required],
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
        details: json [nullable],

        // Salon suggéré pour fusion (merge)
        merge_target_channel_id: text [nullable],
        merge_target_channel_name: text [nullable],

        // Salon créé (split auto) ou archivé
        result_channel_id: text [nullable],

        // Qui a traité l'alerte
        resolved_by: text [nullable],
        resolved_at: timestamp_tz [nullable],
        resolved_note: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, status),
            (guild_id, channel_id),
            (guild_id, created_at),
        ],
    },
}
