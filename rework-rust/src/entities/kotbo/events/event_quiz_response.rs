use runique::prelude::*;

model! {
    EventQuizResponse,
    table: "event_quiz_responses",
    columns: camelCase,
    pk: id => Pk,
    {
        question_id: Pk [required],
        participant_id: Pk [required],

        option_index: int [required],
        is_correct: bool,
        response_time_ms: int [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: EventQuizQuestion via question_id [cascade, cascade] as "event_quiz_responses_questionId_fkey",
        belongs_to: EventParticipant via participant_id [cascade, cascade] as "event_quiz_responses_participantId_fkey",
    },
    meta: {
        unique_together: [
            (question_id, participant_id) as "event_quiz_responses_questionId_participantId_key",
        ],
    },
}
