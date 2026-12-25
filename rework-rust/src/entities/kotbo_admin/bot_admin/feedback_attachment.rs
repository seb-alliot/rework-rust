use runique::prelude::*;

// Fichier joint à un retour. Les octets sont en base : le bot en plafonne le
// nombre et le poids (`feedbackService.ts`).
model! {
    FeedbackAttachment,
    table: "feedback_attachments",
    columns: camelCase,
    pk: id => Pk,
    {
        feedback_id: Pk [required],
        file_name: text [required],
        size_bytes: int [required],
        data: blob [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Feedback via feedback_id [cascade, cascade] as "feedback_attachments_feedbackId_fkey",
    },
    meta: {
        indexes: [
            (feedback_id) as "feedback_attachments_feedbackId_idx",
        ],
    },
}
