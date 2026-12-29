use runique::prelude::*;

model! {
    DailyQuestion,
    table: "daily_questions",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        DailyQuestionStatus as "DailyQuestionStatus": [
            Pending = "PENDING",
            Queued = "QUEUED",
            Open = "OPEN",
            Revealed = "REVEALED",
        ],
    },
    {
        series_id: Pk [required],
        author_id: text [required],
        prompt: text [required],
        // Empty: a free answer.
        choices: array(text) [nullable],
        // The answers accepted. Empty: taking part is enough.
        answers: array(text) [nullable],
        status: choice [enum(DailyQuestionStatus), default: "QUEUED"],
        message_id: text [nullable],
        channel_id: text [nullable],
        published_at: timestamp [nullable],
        reveal_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: DailyQuestionSeries via series_id [cascade, cascade] as "daily_questions_seriesId_fkey",
        has_many: DailyQuestionResponse via question_id as responses,
    },
    meta: {
        indexes: [
            (series_id, status, created_at) as "daily_questions_seriesId_status_createdAt_idx",
            (status, reveal_at) as "daily_questions_status_revealAt_idx",
            (author_id) as "daily_questions_authorId_idx",
        ],
    },
}
