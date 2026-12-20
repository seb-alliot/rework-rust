use runique::prelude::*;

model! {
    StaffCall,
    table: "staff_calls",
    pk: id => Pk,
    enums: {
        CallStatus: [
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
        scheduled_at: timestamp_tz [required],
        ended_at: timestamp_tz [nullable],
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

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via creator_id [cascade],
        belongs_to: Guild via guild_id [cascade],
        has_many: StaffCallInvitee via call_id as invitees,
        has_many: StaffReminder via call_id as reminders,
    },
    meta: {
        indexes: [(guild_id, scheduled_at)],
    },
}
