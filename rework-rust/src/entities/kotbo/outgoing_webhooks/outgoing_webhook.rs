use runique::prelude::*;

model! {
    OutgoingWebhook,
    table: "outgoing_webhooks",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        url: text [required],
        // Secret de signature HMAC, chiffré au repos (utils/secretBox).
        secret: text [required],
        // Noms publics des événements souscrits (« member.joined », « ticket.closed »…).
        events: array(text) [nullable],
        enabled: bool [default: true],

        // Échecs d'affilée, remis à zéro au premier envoi réussi. Au-delà du seuil
        // du service, le webhook se coupe tout seul et `disabledReason` dit pourquoi.
        consecutive_failures: int [default: 0],
        disabled_reason: text [nullable],
        last_delivery_at: timestamp [nullable],
        last_status_code: int [nullable],

        created_by_id: text [required],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "outgoing_webhooks_guildId_fkey",
        has_many: OutgoingWebhookDelivery via webhook_id as deliveries,
    },
    meta: {
        indexes: [
            (guild_id) as "outgoing_webhooks_guildId_idx",
        ],
    },
}
