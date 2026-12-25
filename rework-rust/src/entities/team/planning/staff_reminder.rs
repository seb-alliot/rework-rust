use runique::prelude::*;

model! {
    StaffReminder,
    table: "staff_reminders",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // ID de l'utilisateur Discord à rappeler
        user_id: text [required],
        // ID du salon Discord (null = en MP)
        channel_id: text [nullable],
        // Message de rappel
        message: text [required],
        // Heure à laquelle envoyer le rappel
        target_time: timestamp [required],
        fired: bool [default: false],
        // daily | weekly | monthly (null = once); `targetTime` is then the next one.
        repeat: text [nullable],
        // First date of a repeated reminder, reference of the next ones.
        repeat_from: timestamp [nullable],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // Relations optionnelles avec les éléments du planning
        task_id: Pk [nullable],
        call_id: Pk [nullable],
        meeting_id: Pk [nullable],
    },
    relations: {
        belongs_to: StaffTask via task_id [cascade, cascade] as "staff_reminders_taskId_fkey",
        belongs_to: StaffCall via call_id [cascade, cascade] as "staff_reminders_callId_fkey",
        belongs_to: StaffMeeting via meeting_id [cascade, cascade] as "staff_reminders_meetingId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_reminders_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, fired, target_time) as "staff_reminders_guildId_fired_targetTime_idx",
        ],
    },
}
