use runique::prelude::*;

model! {
    SanctionTier,
    table: "sanction_tiers",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        SanctionType as "SanctionType": [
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
        action: choice [enum(SanctionType), required],
        duration_seconds: int [nullable],
        // Gravité du warn posé par un palier WARN (0 = rappel), ignorée pour les autres actions.
        weight: int [default: 1],
        custom_reason: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: SanctionTable via table_id [cascade, cascade] as "sanction_tiers_tableId_fkey",
    },
    meta: {
        unique_together: [
            (table_id, level) as "sanction_tiers_tableId_level_key",
        ],
    },
}
