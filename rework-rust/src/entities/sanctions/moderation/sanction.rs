use runique::prelude::*;

model! {
    Sanction,
    table: "sanctions",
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
        SanctionStatus as "SanctionStatus": [
            Active = "ACTIVE",
            Resolved = "RESOLVED",
            Failed = "FAILED",
        ],
    },
    {
        guild_id: text [required],
        // Guild of the network where the row was created.
        origin_guild_id: text [nullable],
        kind: choice [enum(SanctionType), required, column: "type"],
        status: choice [enum(SanctionStatus), default: "ACTIVE"],

        target_user_id: text [required],
        target_tag: text [nullable],
        moderator_user_id: text [required],
        moderator_tag: text [nullable],

        reason: text [required],
        duration_seconds: int [nullable],
        expires_at: timestamp [nullable],
        next_action_at: timestamp [nullable],

        // Poids du warn (1 = léger, 2 = normal, 3 = grave). Utilisé par le score
        // pondéré quand warnWeightingEnabled est actif sur la guilde.
        weight: int [default: 1],

        resolved_at: timestamp [nullable],
        resolution_note: text [nullable],
        last_report_reminder_at: timestamp [nullable],
        manager_report_escalated_at: timestamp [nullable],

        // ──────────────────────────────────────────────────────────────────────────
        // Contestation et archivage (module Appels)
        // ──────────────────────────────────────────────────────────────────────────

        // false = verrouillée : le membre ne peut plus la contester, définitivement.
        appealable: bool [default: true],
        appeal_locked_at: timestamp [nullable],
        appeal_locked_by_user_id: text [nullable],
        appeal_lock_reason: text [nullable],

        // Archivée = désactivée mais conservée. Elle disparaît du casier actif et
        // (selon `Guild.countArchivedInWarnScore`) cesse de peser dans le score de
        // warns et l'escalade, sans jamais être effacée.
        archived_at: timestamp [nullable],
        archived_by_user_id: text [nullable],
        archive_reason: text [nullable],

        sanction_table_id: Pk [nullable],

        // Group sanction: id of the first one, carried by it and by its copies on
        // the linked accounts.
        group_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // Casier actif (non archivé) et liste des sanctions contestables
        // Recherches par membre à travers plusieurs serveurs (casier + casier cross-serveur)
    },
    relations: {
        belongs_to: SanctionTable via sanction_table_id [set_null, cascade] as "sanctions_sanctionTableId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "sanctions_guildId_fkey",
        has_many: BanAppealSanction via sanction_id as appeal_entries,
        has_many: SanctionEvidenceFile via sanction_id as evidence_files,
        has_many: SanctionReport via sanction_id as reports,
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "sanctions_guildId_createdAt_idx",
            (guild_id, status, kind) as "sanctions_guildId_status_type_idx",
            (guild_id, archived_at) as "sanctions_guildId_archivedAt_idx",
            (guild_id, target_user_id, archived_at) as "sanctions_guildId_targetUserId_archivedAt_idx",
            (status, next_action_at) as "sanctions_status_nextActionAt_idx",
            (sanction_table_id) as "sanctions_sanctionTableId_idx",
            (target_user_id, created_at) as "sanctions_targetUserId_createdAt_idx",
            (guild_id, group_id) as "sanctions_guildId_groupId_idx",
            (guild_id, moderator_user_id, created_at) as "sanctions_guildId_moderatorUserId_createdAt_idx",
        ],
    },
}
