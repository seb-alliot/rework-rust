use runique::prelude::*;

model! {
    StaffActivity,
    table: "staff_activities",
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: Pk [required],

        // Date de l'activité (format: YYYY-MM-DD)
        activity_date: timestamp_tz [required],
        message_count: int [default: 0],
        voice_minutes: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, staff_user_id, activity_date)],
        indexes: [(guild_id, activity_date)],
    },
}
