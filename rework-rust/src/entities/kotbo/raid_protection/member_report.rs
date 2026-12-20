use runique::prelude::*;

model! {
    MemberReport,
    table: "member_reports",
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
        handled_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, status, created_at),
            (guild_id, target_id),
        ],
    },
}
