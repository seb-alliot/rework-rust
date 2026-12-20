use runique::prelude::*;

model! {
    SanctionTier,
    table: "sanction_tiers",
    pk: id => Pk,
    enums: {
        SanctionTierSanctionType: [
            Warn = "WARN",
            Kick = "KICK",
            Timeout = "TIMEOUT",
            TempBan = "TEMP_BAN",
            Ban = "BAN",
            Softban = "SOFTBAN",
            Jail = "JAIL",
        ],
    },
    {
        table_id: Pk [required],
        // 1, 2, 3...
        level: int [required],
        action: choice [enum(SanctionTierSanctionType), required],
        duration_seconds: int [nullable],
        // Gravité du warn posé par un palier WARN (0 = rappel), ignorée pour les autres actions.
        weight: int [default: 1],
        custom_reason: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: SanctionTable via table_id [cascade],
    },
    meta: {
        unique_together: [(table_id, level)],
    },
}
