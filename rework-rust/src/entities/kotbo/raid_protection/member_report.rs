use runique::prelude::*;

model! {
    MemberReport,
    table: "member_reports",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        reporter_id: text [required],
        target_id: text [required],
        reason: text [required],

        // Contexte optionnel quand le report vise un message précis
        channel_id: text [nullable],
        message_id: text [nullable],
        message_content: text [nullable],

        // PENDING | RESOLVED | DISMISSED
        status: text [default: "PENDING"],
        handled_by_id: text [nullable],
        handled_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_reports_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, status, created_at) as "member_reports_guildId_status_createdAt_idx",
            (guild_id, target_id) as "member_reports_guildId_targetId_idx",
        ],
    },
}
