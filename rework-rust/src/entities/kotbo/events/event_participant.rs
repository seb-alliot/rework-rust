use runique::prelude::*;

model! {
    EventParticipant,
    table: "event_participants",
    pk: id => Pk,
    {
        event_id: Pk [required],
        user_id: text [required],
        guild_id: text [required],

        user_tag: text [nullable],
        username: text [nullable],

        score: int [default: 0],
        last_solve_at: timestamp_tz [nullable],
        metadata: json [nullable],

        profile_id: Pk [required],

        created_at: timestamp_tz [auto_now],

        // Le profil d'un membre liste ses participations par serveur : la cle unique
        // commence par eventId et ne pouvait donc pas servir a ce filtre.
    },
    relations: {
        belongs_to: Event via event_id [cascade],
        belongs_to: MemberProfile via profile_id [cascade],
        has_many: EventQuizResponse via participant_id as responses,
        has_many: EventCtfSolve via participant_id as ctf_solves,
    },
    meta: {
        unique_together: [(event_id, user_id)],
        indexes: [(guild_id, user_id)],
    },
}
