use runique::prelude::*;

model! {
    StaffCall,
    table: "staff_calls",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        CallStatus as "CallStatus": [
            Scheduled = "SCHEDULED",
            Active = "ACTIVE",
            Completed = "COMPLETED",
            Canceled = "CANCELED",
        ],
    },
    {
        guild_id: text [required],
        title: text [required],
        description: text [nullable],
        scheduled_at: timestamp [required],
        ended_at: timestamp [nullable],
        status: choice [enum(CallStatus), default: "SCHEDULED"],

        // ID du StaffMember créateur
        creator_id: Pk [required],

        // "CREATE_NEW", "EXISTING"
        channel_mode: text [required],
        // "VOICE", "STAGE", "THREAD"
        channel_type: text [nullable],
        // ID du salon/thread associé
        discord_channel_id: text [nullable],
        is_temp_channel: bool [default: true],
        // "The call starts" DM sent; back to null when the date changes.
        start_notified_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via creator_id [cascade, cascade] as "staff_calls_creatorId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_calls_guildId_fkey",
        has_many: StaffCallInvitee via call_id as invitees,
        has_many: StaffReminder via call_id as reminders,
    },
    meta: {
        indexes: [
            (guild_id, scheduled_at) as "staff_calls_guildId_scheduledAt_idx",
        ],
    },
}
