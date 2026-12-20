use runique::prelude::*;

// Signalement d'un serveur à la flotte (une ligne par serveur signalant).
model! {
    TagRiskReport,
    table: "tag_risk_reports",
    pk: id => Pk,
    {
        tag_guild_id: text [required],
        reporter_guild_id: text [required],
        // WAVE
        kind: text [required],
        count: int [default: 1],
        created_at: timestamp_tz [auto_now],
        last_at: timestamp_tz [auto_now],
    },
    meta: {
        unique_together: [(tag_guild_id, reporter_guild_id, kind)],
        indexes: [(tag_guild_id)],
    },
}
