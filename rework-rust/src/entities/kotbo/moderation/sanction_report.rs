use runique::prelude::*;

model! {
    SanctionReport,
    table: "sanction_reports",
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
        guild_id: text [required],
        sanction_id: Pk [nullable],

        staff_pseudo: text [required],
        incident_at: timestamp [required],
        member_pseudo: text [required],
        member_reference: text [required],

        sanction_type: choice [enum(SanctionType), required],
        sanction_duration_label: text [nullable],
        broken_rules: text [required],
        detailed_reason: text [required],
        evidence_links: array(text) [nullable, default: []],
        additional_notes: text [nullable],

        created_by_user_id: text [required],
        created_by_tag: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "sanction_reports_guildId_fkey",
        belongs_to: Sanction via sanction_id [set_null, cascade] as "sanction_reports_sanctionId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "sanction_reports_guildId_createdAt_idx",
            (guild_id, sanction_type) as "sanction_reports_guildId_sanctionType_idx",
            (sanction_id) as "sanction_reports_sanctionId_idx",
        ],
    },
}
