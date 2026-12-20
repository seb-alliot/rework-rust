use runique::prelude::*;

model! {
    EventQuizQuestion,
    table: "event_quiz_questions",
    pk: id => Pk,
    enums: {
        EventQuizQuestionEventStatus: [
            Draft = "DRAFT",
            Published = "PUBLISHED",
            Ongoing = "ONGOING",
            Completed = "COMPLETED",
            Cancelled = "CANCELLED",
        ],
    },
    {
        event_id: Pk [required],
        text: text [required],
        image_url: text [nullable],
        // Array of strings or objects { text, emoji }
        options: json [required],
        correct_option_index: int [required],

        sort_order: int [default: 0],
        status: choice [enum(EventQuizQuestionEventStatus), default: "DRAFT"],

        start_time: timestamp_tz [nullable],
        end_time: timestamp_tz [nullable],
    },
    relations: {
        belongs_to: Event via event_id [cascade],
        has_many: EventQuizResponse via question_id as responses,
    },
}
