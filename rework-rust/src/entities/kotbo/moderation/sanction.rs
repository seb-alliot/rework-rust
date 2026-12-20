use runique::prelude::*;

model! {
    Sanction,
    table: "sanctions",
    pk: id => Pk,
    enums: {
        SanctionType: [
            Warn = "WARN",
            Kick = "KICK",
            Timeout = "TIMEOUT",
            TempBan = "TEMP_BAN",
            Ban = "BAN",
            Softban = "SOFTBAN",
            Jail = "JAIL",
        ],
        SanctionStatus: [
            Active = "ACTIVE",
            Resolved = "RESOLVED",
            Failed = "FAILED",
        ],
    },
    {
        guild_id: text [required],
        kind: choice [enum(SanctionType), required],
        status: choice [enum(SanctionStatus), default: "ACTIVE"],

        target_user_id: text [required],
        target_tag: text [nullable],
        moderator_user_id: text [required],
        moderator_tag: text [nullable],

        reason: text [required],
        duration_seconds: int [nullable],
        expires_at: timestamp_tz [nullable],
        next_action_at: timestamp_tz [nullable],

        // Poids du warn (1 = léger, 2 = normal, 3 = grave). Utilisé par le score
        // pondéré quand warnWeightingEnabled est actif sur la guilde.
        weight: int [default: 1],

        resolved_at: timestamp_tz [nullable],
        resolution_note: text [nullable],
        last_report_reminder_at: timestamp_tz [nullable],
        manager_report_escalated_at: timestamp_tz [nullable],

        // ──────────────────────────────────────────────────────────────────────────
        // Contestation et archivage (module Appels)
        // ──────────────────────────────────────────────────────────────────────────

        // false = verrouillée : le membre ne peut plus la contester, définitivement.
        appealable: bool [default: true],
        appeal_locked_at: timestamp_tz [nullable],
        appeal_locked_by_user_id: text [nullable],
        appeal_lock_reason: text [nullable],

        // Archivée = désactivée mais conservée. Elle disparaît du casier actif et
        // (selon `Guild.countArchivedInWarnScore`) cesse de peser dans le score de
        // warns et l'escalade, sans jamais être effacée.
        archived_at: timestamp_tz [nullable],
        archived_by_user_id: text [nullable],
        archive_reason: text [nullable],

        sanction_table_id: Pk [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],

        // Casier actif (non archivé) et liste des sanctions contestables
        // Recherches par membre à travers plusieurs serveurs (casier + casier cross-serveur)
    },
    relations: {
        belongs_to: SanctionTable via sanction_table_id [set_null],
        belongs_to: Guild via guild_id [cascade],
        has_many: BanAppealSanction via sanction_id as appeal_entries,
        has_many: SanctionEvidenceFile via sanction_id as evidence_files,
        has_many: SanctionReport via sanction_id as reports,
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (guild_id, status, kind),
            (guild_id, archived_at),
            (guild_id, target_user_id, archived_at),
            (status, next_action_at),
            (sanction_table_id),
            (target_user_id, created_at),
        ],
    },
}
