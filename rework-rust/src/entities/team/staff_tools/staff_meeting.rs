use runique::prelude::*;

model! {
    StaffMeeting,
    table: "staff_meetings",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        MeetingStatus as "MeetingStatus": [
            Scheduled = "SCHEDULED",
            InProgress = "IN_PROGRESS",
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
        status: choice [enum(MeetingStatus), default: "SCHEDULED"],
        created_by_user_id: text [required],

        discord_message_id: text [nullable],
        discord_event_id: text [nullable],
        // Salon vocal « Lieu » de la réunion (pour reconstruire l'annonce)
        voice_channel_id: text [nullable],

        // Champs pour les notifications de réunion
        // Quand la notification de début a été envoyée
        notification_sent_at: timestamp [nullable],
        // Quand la notification de fin a été envoyée
        notification_end_sent_at: timestamp [nullable],

        // Identifiant IANA du fuseau dans lequel l'organisateur a saisi l'heure.
        // `null` = repli sur le fuseau du serveur : sert a re-afficher l'edition
        // dans le meme fuseau que la creation et a formater les libelles envoyes
        // aux participants, meme si l'admin de la guilde a change le defaut entre-temps.
        timezone: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_meetings_guildId_fkey",
        has_many: StaffReminder via meeting_id as reminders,
        has_many: StaffMeetingPresence via meeting_id as presences,
    },
    meta: {
        indexes: [
            (guild_id, scheduled_at) as "staff_meetings_guildId_scheduledAt_idx",
        ],
    },
}
