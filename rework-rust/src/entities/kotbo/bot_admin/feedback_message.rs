use runique::prelude::*;

model! {
    FeedbackMessage,
    table: "feedback_messages",
    columns: camelCase,
    pk: id => Pk,
    {
        feedback_id: Pk [required],
        author_id: text [required],
        author_name: text [required],
        from_staff: bool [default: false],
        content: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Feedback via feedback_id [cascade, cascade] as "feedback_messages_feedbackId_fkey",
    },
    meta: {
        indexes: [
            (feedback_id, created_at) as "feedback_messages_feedbackId_createdAt_idx",
        ],
    },
}
