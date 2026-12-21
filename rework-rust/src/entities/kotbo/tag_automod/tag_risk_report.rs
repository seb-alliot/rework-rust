use runique::prelude::*;

// Signalement d'un serveur à la flotte (une ligne par serveur signalant).
model! {
    TagRiskReport,
    table: "tag_risk_reports",
    columns: camelCase,
    pk: id => Pk,
    {
        tag_guild_id: text [required],
        reporter_guild_id: text [required],
        // WAVE
        kind: text [required],
        count: int [default: 1],
        created_at: timestamp [auto_now],
        last_at: timestamp [auto_now],
    },
    meta: {
        unique_together: [
            (tag_guild_id, reporter_guild_id, kind) as "tag_risk_reports_tagGuildId_reporterGuildId_kind_key",
        ],
        indexes: [
            (tag_guild_id) as "tag_risk_reports_tagGuildId_idx",
        ],
    },
}
