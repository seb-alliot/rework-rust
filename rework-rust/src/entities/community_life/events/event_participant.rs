use runique::prelude::*;

model! {
    EventParticipant,
    table: "event_participants",
    columns: camelCase,
    pk: id => Pk,
    {
        event_id: Pk [required],
        user_id: text [required],
        guild_id: text [required],

        user_tag: text [nullable],
        username: text [nullable],

        score: int [default: 0],
        last_solve_at: timestamp [nullable],
        metadata: json_binary [nullable],

        created_at: timestamp [auto_now],

        // Le profil d'un membre liste ses participations par serveur : la cle unique
        // commence par eventId et ne pouvait donc pas servir a ce filtre.
    },
    relations: {
        belongs_to: Event via event_id [cascade, cascade] as "event_participants_eventId_fkey",
        belongs_to: MemberProfile via (guild_id, user_id) to (guild_id, user_id) [cascade, cascade] as "event_participants_guildId_userId_fkey",
        has_many: EventQuizResponse via participant_id as responses,
        has_many: EventCtfSolve via participant_id as ctf_solves,
    },
    meta: {
        unique_together: [
            (event_id, user_id) as "event_participants_eventId_userId_key",
        ],
        indexes: [
            (guild_id, user_id) as "event_participants_guildId_userId_idx",
        ],
    },
}
