use runique::prelude::*;

model! {
    Event,
    table: "events",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        EventType as "EventType": [
            Quiz = "QUIZ",
            Ctf = "CTF",
            Custom = "CUSTOM",
            Tournament = "TOURNAMENT",
            Advent = "ADVENT",
            EggHunt = "EGG_HUNT",
        ],
        EventStatus as "EventStatus": [
            Draft = "DRAFT",
            Published = "PUBLISHED",
            Ongoing = "ONGOING",
            Completed = "COMPLETED",
            Cancelled = "CANCELLED",
        ],
    },
    {
        guild_id: text [required],
        title: text [required],
        description: text [nullable],
        kind: choice [enum(EventType), required, column: "type"],
        status: choice [enum(EventStatus), default: "DRAFT"],
        channel_id: text [nullable],
        message_id: text [nullable],

        // Custom event fields
        // ID du GuildScheduledEvent Discord natif
        discord_event_id: text [nullable],
        // Salon où envoyer l'embed d'annonce
        announcement_channel_id: text [nullable],
        // ID du message d'annonce
        announcement_message_id: text [nullable],
        // Formulaire d'inscription lié (optionnel)
        form_id: Pk [nullable],

        // "MEMBER_COUNT", "SCHEDULED"
        trigger_type: text [nullable],
        // "1000", "2026-06-05T20:00:00Z"
        trigger_value: text [nullable],
        // "PENDING", "TRIGGERED", "FAILED"
        trigger_status: text [default: "PENDING"],
        // Événement personnalisé : rappel envoyé aux inscrits. Remis à null quand la date change.
        reminder_sent_at: timestamp [nullable],

        // { themeColor, etc. }
        config: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "events_guildId_fkey",
        belongs_to: CustomForm via form_id [set_null, cascade] as "events_formId_fkey",
        has_many: CustomEventRegistration via event_id as registrations,
        has_many: EventTournamentMatch via event_id as tournament_matches,
        has_many: EventQuizQuestion via event_id as questions,
        has_many: EventParticipant via event_id as participants,
        has_many: EventCtfChallenge via event_id as ctf_challenges,
        has_many: EventAdventOpening via event_id as advent_openings,
        has_many: EventEgg via event_id as eggs,
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "events_guildId_createdAt_idx",
        ],
    },
}
