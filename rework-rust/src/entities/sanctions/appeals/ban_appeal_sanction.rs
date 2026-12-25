use runique::prelude::*;

// Une sanction contestée dans un appel, avec son verdict propre.
//
// Le type, la raison et la date sont recopiés à la soumission : le verdict
// DELETED efface la ligne `Sanction`, et sans cette photo l'appel deviendrait
// illisible juste après avoir été tranché.
model! {
    BanAppealSanction,
    table: "ban_appeal_sanctions",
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
        AppealItemOutcome as "AppealItemOutcome": [
            Pending = "PENDING",
            Upheld = "UPHELD",
            Archived = "ARCHIVED",
            Deleted = "DELETED",
            Locked = "LOCKED",
        ],
    },
    {
        appeal_id: Pk [required],
        guild_id: text [required],

        // SetNull plutôt que Cascade : la suppression de la sanction est un verdict
        // possible, elle ne doit pas emporter la trace de l'appel.
        sanction_id: Pk [nullable],

        // Photo de la sanction au moment de la contestation
        sanction_type: choice [enum(SanctionType), required],
        sanction_reason: text [required],
        sanction_created_at: timestamp [required],
        moderator_user_id: text [nullable],
        moderator_tag: text [nullable],

        // Argumentaire du membre pour CETTE sanction
        member_statement: text [nullable],

        outcome: choice [enum(AppealItemOutcome), default: "PENDING"],
        outcome_note: text [nullable],
        decided_at: timestamp [nullable],
        decided_by_user_id: text [nullable],
        decided_by_tag: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: BanAppeal via appeal_id [cascade, cascade] as "ban_appeal_sanctions_appealId_fkey",
        belongs_to: Sanction via sanction_id [set_null, cascade] as "ban_appeal_sanctions_sanctionId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "ban_appeal_sanctions_guildId_fkey",
    },
    meta: {
        indexes: [
            (appeal_id) as "ban_appeal_sanctions_appealId_idx",
            (guild_id, outcome) as "ban_appeal_sanctions_guildId_outcome_idx",
            (sanction_id) as "ban_appeal_sanctions_sanctionId_idx",
        ],
    },
}
