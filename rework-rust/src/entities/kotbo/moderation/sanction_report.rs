use runique::prelude::*;

model! {
    SanctionReport,
    table: "sanction_reports",
    pk: id => Pk,
    enums: {
        SanctionReportSanctionType: [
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
        incident_at: timestamp_tz [required],
        member_pseudo: text [required],
        member_reference: text [required],

        sanction_type: choice [enum(SanctionReportSanctionType), required],
        sanction_duration_label: text [nullable],
        broken_rules: text [required],
        detailed_reason: text [required],
        evidence_links: json [default: "[]"],
        additional_notes: text [nullable],

        created_by_user_id: text [required],
        created_by_tag: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: Sanction via sanction_id [set_null],
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (guild_id, sanction_type),
            (sanction_id),
        ],
    },
}
