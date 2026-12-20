use runique::prelude::*;

// Une sanction contestée dans un appel, avec son verdict propre.
//
// Le type, la raison et la date sont recopiés à la soumission : le verdict
// DELETED efface la ligne `Sanction`, et sans cette photo l'appel deviendrait
// illisible juste après avoir été tranché.
model! {
    BanAppealSanction,
    table: "ban_appeal_sanctions",
    pk: id => Pk,
    enums: {
        BanAppealSanctionSanctionType: [
            Warn = "WARN",
            Kick = "KICK",
            Timeout = "TIMEOUT",
            TempBan = "TEMP_BAN",
            Ban = "BAN",
            Softban = "SOFTBAN",
            Jail = "JAIL",
        ],
        AppealItemOutcome: [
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
        sanction_type: choice [enum(BanAppealSanctionSanctionType), required],
        sanction_reason: text [required],
        sanction_created_at: timestamp_tz [required],
        moderator_user_id: text [nullable],
        moderator_tag: text [nullable],

        // Argumentaire du membre pour CETTE sanction
        member_statement: text [nullable],

        outcome: choice [enum(AppealItemOutcome), default: "PENDING"],
        outcome_note: text [nullable],
        decided_at: timestamp_tz [nullable],
        decided_by_user_id: text [nullable],
        decided_by_tag: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: BanAppeal via appeal_id [cascade],
        belongs_to: Sanction via sanction_id [set_null],
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (appeal_id),
            (guild_id, outcome),
            (sanction_id),
        ],
    },
}
