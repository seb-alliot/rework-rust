use runique::prelude::*;

model! {
    OutgoingWebhookDelivery,
    table: "outgoing_webhook_deliveries",
    pk: id => Pk,
    {
        webhook_id: Pk [required],
        guild_id: text [required],
        event: text [required],
        payload: json [required],

        // PENDING (à envoyer ou à relancer), SUCCESS, FAILED (relances épuisées).
        status: text [default: "PENDING"],
        attempts: int [default: 0],
        next_attempt_at: timestamp_tz [nullable],
        response_status: int [nullable],
        // Début de la réponse, ou message d'erreur réseau, tronqué.
        response_body: text [nullable],
        duration_ms: int [nullable],
        delivered_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: OutgoingWebhook via webhook_id [cascade],
    },
    meta: {
        indexes: [
            (webhook_id, created_at),
            (status, next_attempt_at),
            (guild_id, created_at),
        ],
    },
}
