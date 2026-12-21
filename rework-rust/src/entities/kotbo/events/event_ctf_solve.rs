use runique::prelude::*;

model! {
    EventCtfSolve,
    table: "event_ctf_solves",
    columns: camelCase,
    pk: id => Pk,
    {
        challenge_id: Pk [required],
        participant_id: Pk [required],
        solved_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: EventCtfChallenge via challenge_id [cascade, cascade] as "event_ctf_solves_challengeId_fkey",
        belongs_to: EventParticipant via participant_id [cascade, cascade] as "event_ctf_solves_participantId_fkey",
    },
    meta: {
        unique_together: [
            (challenge_id, participant_id) as "event_ctf_solves_challengeId_participantId_key",
        ],
    },
}
