use runique::prelude::*;

model! {
    BroadcastLog,
    table: "broadcast_logs",
    pk: id => Pk,
    {
        sent_by: text [required],
        title: text [required],
        message: text [required],
        color: text [default: "#5865F2"],
        thumbnail_url: text [nullable],
        image_url: text [nullable],
        footer_text: text [nullable],
        // ALL, ACTIVATED, CUSTOM
        target: text [default: "ALL"],
        target_guilds: json [default: "[]"],
        // NEWS, PUBLIC, STAFF, FALLBACK
        channel_pref: text [default: "NEWS"],

        // Sondage interserveur : vide = annonce simple, sinon un bouton par option.
        poll_options: json [default: "[]"],
        // clôture du sondage ou de la demande d'avis
        poll_closes_at: timestamp_tz [nullable],

        // Demande d'avis : libellé du bouton qui ouvre un formulaire (exclusif avec le sondage).
        feedback_label: text [nullable],

        // Variantes par langue : { en: { title?, message?, footerText? } }. Le texte de base est en français.
        translations: json [nullable],

        success_count: int [default: 0],
        fail_count: int [default: 0],
        total_targeted: int [default: 0],

        // DRAFT | SCHEDULED | SENDING | SENT | CANCELLED | FAILED
        status: text [default: "SENT"],
        scheduled_at: timestamp_tz [nullable],
        started_at: timestamp_tz [nullable],
        finished_at: timestamp_tz [nullable],
        cancelled_by: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        has_many: BroadcastDelivery via broadcast_id as deliveries,
        has_many: BroadcastPollVote via broadcast_id as poll_votes,
        has_many: BroadcastFeedback via broadcast_id as feedbacks,
    },
    meta: {
        indexes: [
            (status),
            (scheduled_at),
            (created_at),
        ],
    },
}
