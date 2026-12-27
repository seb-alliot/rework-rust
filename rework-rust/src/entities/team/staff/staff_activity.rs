use runique::prelude::*;

model! {
    StaffActivity,
    table: "staff_activities",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: Pk [required],

        // Date de l'activité (format: YYYY-MM-DD)
        activity_date: timestamp [required],
        message_count: int [default: 0],
        voice_minutes: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "staff_activities_staffUserId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, staff_user_id, activity_date) as "staff_activities_guildId_staffUserId_activityDate_key",
        ],
        indexes: [
            (guild_id, activity_date) as "staff_activities_guildId_activityDate_idx",
            (staff_user_id, activity_date) as "staff_activities_staffUserId_activityDate_idx",
        ],
    },
}
