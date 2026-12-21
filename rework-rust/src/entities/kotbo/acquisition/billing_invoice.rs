use runique::prelude::*;

// Facture Stripe, recopiée localement.
//
// `BillingEvent` garde les webhooks bruts trois jours, le temps de servir de
// verrou d'idempotence : ce n'est pas un historique comptable. Sans cette
// table, le seul chiffre d'affaires disponible serait une estimation à partir
// de `displayPriceCents`, fausse dès qu'intervient une remise, une taxe, un
// prix négocié ou un remboursement.
//
// Alimentée par le webhook `invoice.paid` et rattrapée par le cron
// `billing-invoice-sync`, qui va rechercher ce que le webhook a manqué.
model! {
    BillingInvoice,
    table: "billing_invoices",
    columns: camelCase,
    // `in_...` de Stripe. L'identité vient de Stripe : rejouer un webhook ou
    // relancer la reprise ne crée pas de doublon.
    pk: id => Pk,
    {
        guild_id: text [nullable],
        customer_id: text [nullable],
        subscription_id: text [nullable],

        plan: text [required],
        interval: text [nullable],
        // paid | open | void | uncollectible | draft
        status: text [required],

        currency: text [default: "eur"],
        subtotal_cents: int [default: 0],
        discount_cents: int [default: 0],
        tax_cents: int [default: 0],
        total_cents: int [default: 0],
        amount_paid_cents: int [default: 0],
        amount_refunded_cents: int [default: 0],

        period_start: timestamp [nullable],
        period_end: timestamp [nullable],
        issued_at: timestamp [required],
        paid_at: timestamp [nullable],

        // `webhook` ou `backfill`. Distingue ce qui a été observé en direct de ce
        // qui a été rattrapé après coup, quand les deux chemins se recouvrent.
        ingested_by: text [default: "webhook"],
    },
    meta: {
        indexes: [
            (guild_id, issued_at) as "billing_invoices_guildId_issuedAt_idx",
            (issued_at) as "billing_invoices_issuedAt_idx",
            (status) as "billing_invoices_status_idx",
            (subscription_id) as "billing_invoices_subscriptionId_idx",
        ],
    },
}
