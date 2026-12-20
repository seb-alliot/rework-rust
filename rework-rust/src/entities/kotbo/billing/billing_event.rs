use runique::prelude::*;

// Événement Stripe reçu sur le webhook.
//
// Stripe garantit *au moins* une livraison, pas exactement une : le même
// événement peut arriver deux fois (retransmission après un timeout, rejeu
// manuel depuis le tableau de bord Stripe). Sans cette table, un
// `invoice.paid` rejoué prolongerait l'accès une seconde fois.
//
// L'identifiant est celui de Stripe (`evt_...`) : l'insertion échoue au second
// passage, ce qui suffit à rendre le traitement idempotent sans verrou.
model! {
    BillingEvent,
    table: "billing_events",
    // `evt_...`, tel que fourni par Stripe.
    pk: id => Pk,
    {
        // Type de l'événement (`checkout.session.completed`, `invoice.paid`…).
        kind: text [required],
        // Serveur concerné, lu dans les métadonnées de l'objet Stripe. Null quand
        // l'événement n'a pas pu être rattaché : on le garde quand même, c'est
        // précisément ce cas qu'on veut pouvoir retrouver après coup.
        guild_id: text [nullable],
        // Payload brut, conservé pour rejouer ou auditer un cas litigieux. Purgé par
        // le cron `billing-events-prune` au-delà de la période de rétention.
        payload: json [required],
        // Message d'erreur si le traitement a échoué. Null quand tout s'est bien passé.
        error: text [nullable],
        received_at: timestamp_tz [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, received_at),
            (received_at),
        ],
    },
}
