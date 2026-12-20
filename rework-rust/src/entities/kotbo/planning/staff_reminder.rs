use runique::prelude::*;

model! {
    StaffReminder,
    table: "staff_reminders",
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
        target_time: timestamp_tz [required],
        fired: bool [default: false],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],

        // Relations optionnelles avec les éléments du planning
        task_id: Pk [nullable],
        call_id: Pk [nullable],
        meeting_id: Pk [nullable],
    },
    relations: {
        belongs_to: StaffTask via task_id [cascade],
        belongs_to: StaffCall via call_id [cascade],
        belongs_to: StaffMeeting via meeting_id [cascade],
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id, fired, target_time)],
    },
}
