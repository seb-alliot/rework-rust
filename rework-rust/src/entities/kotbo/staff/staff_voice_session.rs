use runique::prelude::*;

model! {
    StaffVoiceSession,
    table: "staff_voice_sessions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: Pk [required],
        channel_id: text [required],
        channel_name: text [nullable],
        joined_at: timestamp [required],
        left_at: timestamp [nullable],
        duration_seconds: int [nullable],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "staff_voice_sessions_staffUserId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id) as "staff_voice_sessions_guildId_staffUserId_idx",
            (joined_at) as "staff_voice_sessions_joinedAt_idx",
        ],
    },
}
