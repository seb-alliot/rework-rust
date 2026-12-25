use runique::prelude::*;

// Retour envoyé depuis le dashboard (bug, suggestion, avis) : suivi par statut
// et conversation entre l'auteur et les admins globaux.
model! {
    Feedback,
    table: "feedbacks",
    columns: camelCase,
    pk: id => Pk,
    {
        user_id: text [required],
        username: text [required],
        // retour | bloquage | suggestion | autre
        kind: text [required, column: "type"],
        message: text [required],
        url: text [required],
        guild_id: text [nullable],
        // NEW | ACKNOWLEDGED | PLANNED | DONE | DECLINED
        status: text [default: "NEW"],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        has_many: FeedbackMessage via feedback_id as messages,
        has_many: FeedbackAttachment via feedback_id as attachments,
    },
    meta: {
        indexes: [
            (user_id, created_at) as "feedbacks_userId_createdAt_idx",
            (status, created_at) as "feedbacks_status_createdAt_idx",
        ],
    },
}
