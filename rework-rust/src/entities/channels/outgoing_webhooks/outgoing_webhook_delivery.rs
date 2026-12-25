use runique::prelude::*;

model! {
    OutgoingWebhookDelivery,
    table: "outgoing_webhook_deliveries",
    columns: camelCase,
    pk: id => Pk,
    {
        webhook_id: Pk [required],
        guild_id: text [required],
        event: text [required],
        payload: json_binary [required],

        // PENDING (à envoyer ou à relancer), SUCCESS, FAILED (relances épuisées).
        status: text [default: "PENDING"],
        attempts: int [default: 0],
        next_attempt_at: timestamp [nullable],
        response_status: int [nullable],
        // Début de la réponse, ou message d'erreur réseau, tronqué.
        response_body: text [nullable],
        duration_ms: int [nullable],
        delivered_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: OutgoingWebhook via webhook_id [cascade, cascade] as "outgoing_webhook_deliveries_webhookId_fkey",
    },
    meta: {
        indexes: [
            (webhook_id, created_at) as "outgoing_webhook_deliveries_webhookId_createdAt_idx",
            (status, next_attempt_at) as "outgoing_webhook_deliveries_status_nextAttemptAt_idx",
            (guild_id, created_at) as "outgoing_webhook_deliveries_guildId_createdAt_idx",
        ],
    },
}
