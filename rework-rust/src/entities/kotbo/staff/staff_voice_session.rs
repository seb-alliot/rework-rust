use runique::prelude::*;

model! {
    StaffVoiceSession,
    table: "staff_voice_sessions",
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: Pk [required],
        channel_id: text [required],
        channel_name: text [nullable],
        joined_at: timestamp_tz [required],
        left_at: timestamp_tz [nullable],
        duration_seconds: int [nullable],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id),
            (joined_at),
        ],
    },
}
