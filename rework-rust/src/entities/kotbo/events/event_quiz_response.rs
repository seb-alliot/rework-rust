use runique::prelude::*;

model! {
    EventQuizResponse,
    table: "event_quiz_responses",
    pk: id => Pk,
    {
        question_id: Pk [required],
        participant_id: Pk [required],

        option_index: int [required],
        is_correct: bool,
        response_time_ms: int [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: EventQuizQuestion via question_id [cascade],
        belongs_to: EventParticipant via participant_id [cascade],
    },
    meta: {
        unique_together: [(question_id, participant_id)],
    },
}
