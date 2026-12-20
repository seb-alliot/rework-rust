use runique::prelude::*;

// Retour envoyé depuis le dashboard (bug, suggestion, avis) : suivi par statut
// et conversation entre l'auteur et les admins globaux.
model! {
    Feedback,
    table: "feedbacks",
    pk: id => Pk,
    {
        user_id: text [required],
        username: text [required],
        // retour | bloquage | suggestion | autre
        kind: text [required],
        message: text [required],
        url: text [required],
        guild_id: text [nullable],
        // NEW | ACKNOWLEDGED | PLANNED | DONE | DECLINED
        status: text [default: "NEW"],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        has_many: FeedbackMessage via feedback_id as messages,
    },
    meta: {
        indexes: [
            (user_id, created_at),
            (status, created_at),
        ],
    },
}
