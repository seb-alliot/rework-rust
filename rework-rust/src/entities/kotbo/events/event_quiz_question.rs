use runique::prelude::*;

model! {
    EventQuizQuestion,
    table: "event_quiz_questions",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        EventStatus as "EventStatus": [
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
        options: json_binary [required],
        correct_option_index: int [required],

        sort_order: int [default: 0],
        status: choice [enum(EventStatus), default: "DRAFT"],

        start_time: timestamp [nullable],
        end_time: timestamp [nullable],
    },
    relations: {
        belongs_to: Event via event_id [cascade, cascade] as "event_quiz_questions_eventId_fkey",
        has_many: EventQuizResponse via question_id as responses,
    },
}
