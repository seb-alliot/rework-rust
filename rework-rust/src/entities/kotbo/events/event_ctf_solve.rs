use runique::prelude::*;

model! {
    EventCtfSolve,
    table: "event_ctf_solves",
    pk: id => Pk,
    {
        challenge_id: Pk [required],
        participant_id: Pk [required],
        solved_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: EventCtfChallenge via challenge_id [cascade],
        belongs_to: EventParticipant via participant_id [cascade],
    },
    meta: {
        unique_together: [(challenge_id, participant_id)],
    },
}
