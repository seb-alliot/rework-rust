use runique::prelude::*;

model! {
    DailyQuestionResponse,
    table: "daily_question_responses",
    columns: camelCase,
    pk: id => Pk,
    {
        question_id: Pk [required],
        user_id: text [required],
        answer: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: DailyQuestion via question_id [cascade, cascade] as "daily_question_responses_questionId_fkey",
    },
    meta: {
        unique_together: [
            (question_id, user_id) as "daily_question_responses_questionId_userId_key",
        ],
        indexes: [
            (user_id) as "daily_question_responses_userId_idx",
        ],
    },
}
