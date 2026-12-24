use runique::prelude::*;

// Reports against the same member merged into one case (see
// `RaidProtectionConfig.reportsGrouping`), handled at once.
model! {
    ReportIncident,
    table: "report_incidents",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        target_id: text [required],

        // OPEN | ACCEPTED | REFUSED | CLOSED (by a sanction of the member)
        status: text [default: "OPEN"],
        urgent: bool [default: false],
        // Staff message and thread of the incident
        channel_id: text [nullable],
        message_id: text [nullable],
        thread_id: text [nullable],
        handled_by_id: text [nullable],
        handled_at: timestamp [nullable],
        // Refusal note, shown to the reporter if the level of detail allows it
        note: text [nullable],
        // Preventive timeout set by a trusted member
        preventive_sanction_id: text [nullable],
        closed_by_sanction_id: text [nullable],
        last_report_at: timestamp [auto_now],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "report_incidents_guildId_fkey",
        has_many: MemberReport via incident_id as reports,
    },
    meta: {
        indexes: [
            (guild_id, target_id, status) as "report_incidents_guildId_targetId_status_idx",
            (guild_id, status, created_at) as "report_incidents_guildId_status_createdAt_idx",
        ],
    },
}
