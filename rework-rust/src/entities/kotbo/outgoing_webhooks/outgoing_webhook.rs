use runique::prelude::*;

model! {
    OutgoingWebhook,
    table: "outgoing_webhooks",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        url: text [required],
        // Secret de signature HMAC, chiffré au repos (utils/secretBox).
        secret: text [required],
        // Noms publics des événements souscrits (« member.joined », « ticket.closed »…).
        events: json [default: "[]"],
        enabled: bool [default: true],

        // Échecs d'affilée, remis à zéro au premier envoi réussi. Au-delà du seuil
        // du service, le webhook se coupe tout seul et `disabledReason` dit pourquoi.
        consecutive_failures: int [default: 0],
        disabled_reason: text [nullable],
        last_delivery_at: timestamp_tz [nullable],
        last_status_code: int [nullable],

        created_by_id: text [required],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: OutgoingWebhookDelivery via webhook_id as deliveries,
    },
    meta: {
        indexes: [(guild_id)],
    },
}
